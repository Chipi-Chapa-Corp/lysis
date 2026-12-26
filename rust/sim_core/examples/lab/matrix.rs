use super::nash::{best_reply_gain, diversity, replicator, support, symmetric_nash};
use super::quality::Quality;
use super::stats::{bradley_terry, redraw, Estimate};
use super::*;
use serde::{Deserialize, Serialize};

const REPLICATES: usize = 200;
const TOXIC: f64 = 0.8;
const GRID: usize = 400;

#[derive(Debug, Serialize, Deserialize)]
pub struct TierReport {
    pub budget: f32,
    pub rounds: usize,
    pub fights: usize,
    pub first_seat: Estimate,
    pub builds: Vec<BuildLine>,
    pub scores: Vec<Vec<f64>>,
    pub toxic_observed: f64,
    pub toxic_expected: f64,
    pub transitivity_observed: f64,
    pub transitivity: f64,
    pub noise_share: f64,
    pub support: Estimate,
    pub diversity: Estimate,
    pub gain_over_uniform: Estimate,
    pub solver_gain: f64,
    pub gain_over_nash: Estimate,
    pub replicator_gain: f64,
    pub quality: Quality,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BuildLine {
    pub name: String,
    pub score: Estimate,
    pub decisive: Estimate,
    pub elo: f64,
    pub nash_share: Estimate,
    pub worst_foe: String,
    pub worst_score: f64,
}

pub struct TierRun {
    pub budget: f32,
    pub rounds: usize,
    pub games: Vec<Vec<Rematch>>,
}

pub fn pairs() -> Vec<(usize, usize)> {
    (0..N).flat_map(|a| (a + 1..N).map(move |b| (a, b))).collect()
}

pub fn run(rules: &Rules, budget: f32, rounds: usize, seeds: u64) -> TierRun {
    let pairs = pairs();
    let mut games = parallel(pairs.len() * rounds, |job| {
        let (a, b) = pairs[job / rounds];
        rematch(rules, seeds + job as u64, &Fighter::new(a, budget, GOOD), &Fighter::new(b, budget, GOOD))
    })
    .into_iter();
    TierRun { budget, rounds, games: pairs.iter().map(|_| games.by_ref().take(rounds).collect()).collect() }
}

struct Verdict {
    rates: Vec<f64>,
    mixture: Vec<f64>,
    gain_over_uniform: f64,
}

impl TierRun {
    pub fn bouts(&self) -> impl Iterator<Item = &Bout> {
        self.games.iter().flatten().flat_map(|r| &r.0)
    }

    fn table(&self, draws: impl Fn(usize) -> Vec<usize>) -> Vec<Vec<f64>> {
        let mut table = vec![vec![0.5; N]; N];
        for (pair, (a, b)) in pairs().into_iter().enumerate() {
            let rounds = draws(pair);
            let score = rounds.iter().map(|&r| self.games[pair][r].score() as f64).sum::<f64>() / rounds.len() as f64;
            (table[a][b], table[b][a]) = (score, 1.0 - score);
        }
        table
    }

    pub fn scores(&self) -> Vec<Vec<f64>> {
        self.table(|_| (0..self.rounds).collect())
    }

    fn noise(&self) -> f64 {
        let spread = |games: &Vec<Rematch>| {
            let scores: Vec<f64> = games.iter().map(|r| r.score() as f64).collect();
            let mean = scores.iter().sum::<f64>() / scores.len() as f64;
            scores.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / (scores.len() - 1) as f64 / scores.len() as f64
        };
        self.games.iter().map(spread).sum::<f64>() / self.games.len() as f64
    }

    pub fn report(&self) -> TierReport {
        assert!(self.rounds >= 2, "error bars need at least two paired seeds per matchup");
        let scores = self.scores();
        let truth = judge(&scores);
        let replicates = parallel(REPLICATES, |k| {
            let seed = |pair: usize| Dice((k * 1009 + pair * 7919) as u64);
            judge(&self.table(|pair| redraw(&mut seed(pair), self.rounds)))
        });
        let estimate = |value: f64, of: &dyn Fn(&Verdict) -> f64| Estimate::from_samples(value as f32, replicates.iter().map(|v| of(v) as f32).collect());
        let payoff = payoff(&scores);
        let strength = bradley_terry(&scores);
        let decided: Vec<&Bout> = self.bouts().filter(|b| b.decided()).collect();
        let (toxic_observed, toxic_expected) = self.toxicity(&scores);
        let (transitivity_observed, transitivity) = self.transitivity(&scores, &strength);
        let builds = (0..N).map(|b| {
            let foe = (0..N).filter(|&foe| foe != b).min_by(|&x, &y| scores[b][x].total_cmp(&scores[b][y])).unwrap();
            let own = pairs().into_iter().zip(&self.games).filter(|((x, y), _)| *x == b || *y == b);
            let results = own.flat_map(|((x, _), games)| games.iter().flat_map(move |r| [r.0[0].score_of((x != b) as usize), r.0[1].score_of((x == b) as usize)]));
            let decisive: Vec<f32> = results.filter(|s| *s != 0.5).collect();
            BuildLine {
                name: BUILDS[b].name.to_string(),
                score: estimate(truth.rates[b], &|v| v.rates[b]),
                decisive: Estimate::wilson(decisive.iter().sum(), decisive.len() as f32),
                elo: 400.0 * strength[b].log10(),
                nash_share: estimate(truth.mixture[b], &|v| v.mixture[b]),
                worst_foe: BUILDS[foe].name.to_string(),
                worst_score: scores[b][foe],
            }
        });
        TierReport {
            budget: self.budget,
            rounds: self.rounds,
            fights: self.bouts().count(),
            first_seat: Estimate::wilson(decided.iter().map(|b| b.score()).sum(), decided.len() as f32),
            builds: builds.collect(),
            toxic_observed,
            toxic_expected,
            transitivity_observed,
            transitivity,
            noise_share: self.noise() / variance(&scores),
            support: estimate(support(&truth.mixture) as f64, &|v| support(&v.mixture) as f64),
            diversity: estimate(diversity(&truth.mixture), &|v| diversity(&v.mixture)),
            gain_over_uniform: Estimate::unbiased_gain(truth.gain_over_uniform as f32, replicates.iter().map(|v| v.gain_over_uniform as f32).collect()),
            solver_gain: best_reply_gain(&payoff, &truth.mixture),
            gain_over_nash: estimate(replicates.iter().map(|v| best_reply_gain(&payoff, &v.mixture)).sum::<f64>() / REPLICATES as f64, &|v| best_reply_gain(&payoff, &v.mixture)),
            replicator_gain: best_reply_gain(&payoff, &replicator(&payoff)),
            quality: Quality::of(self.bouts()),
            scores,
        }
    }

    fn toxicity(&self, scores: &[Vec<f64>]) -> (f64, f64) {
        let shares: Vec<f64> = pairs().into_iter().map(|(a, b)| scores[a][b]).collect();
        let observed = shares.iter().filter(|s| **s > TOXIC || **s < 1.0 - TOXIC).count() as f64 / shares.len() as f64;
        let spread = variance(scores);
        let prior = ((0.25 / (spread - self.noise()).max(1e-3) - 1.0) * 0.5).max(0.05);
        let games = self.rounds as f64 * 2.0;
        let lopsided = |share: f64| {
            let grid = (0..GRID).map(|k| (k as f64 + 0.5) / GRID as f64);
            let weights: Vec<(f64, f64)> = grid.map(|p| (p, ((prior - 1.0 + share * games) * p.ln() + (prior - 1.0 + (1.0 - share) * games) * (1.0 - p).ln()).exp())).collect();
            let total: f64 = weights.iter().map(|w| w.1).sum();
            weights.iter().filter(|(p, _)| *p > TOXIC || *p < 1.0 - TOXIC).map(|w| w.1).sum::<f64>() / total
        };
        (observed, shares.iter().map(|s| lopsided(*s)).sum::<f64>() / shares.len() as f64)
    }

    fn transitivity(&self, scores: &[Vec<f64>], strength: &[f64]) -> (f64, f64) {
        let predicted = |a: usize, b: usize| strength[a] / (strength[a] + strength[b]);
        let count = pairs().len() as f64;
        let mean = |gap: &dyn Fn(usize, usize) -> f64| pairs().into_iter().map(|(a, b)| gap(a, b).powi(2)).sum::<f64>() / count;
        let (total, residual, noise) = (mean(&|a, b| scores[a][b] - 0.5), mean(&|a, b| scores[a][b] - predicted(a, b)), self.noise());
        let fitted_noise = noise * (1.0 - (N - 1) as f64 / count);
        (1.0 - residual / total, 1.0 - (residual - fitted_noise).max(0.0) / (total - noise).max(1e-6))
    }
}

fn variance(scores: &[Vec<f64>]) -> f64 {
    pairs().into_iter().map(|(a, b)| (scores[a][b] - 0.5).powi(2)).sum::<f64>() / pairs().len() as f64
}

fn payoff(scores: &[Vec<f64>]) -> Vec<Vec<f64>> {
    scores.iter().map(|row| row.iter().map(|s| s - 0.5).collect()).collect()
}

fn judge(scores: &[Vec<f64>]) -> Verdict {
    let payoff = payoff(scores);
    let rates = scores.iter().enumerate().map(|(b, row)| (row.iter().sum::<f64>() - row[b]) / (N - 1) as f64);
    Verdict { rates: rates.collect(), mixture: symmetric_nash(&payoff).0, gain_over_uniform: best_reply_gain(&payoff, &vec![1.0 / N as f64; N]) }
}
