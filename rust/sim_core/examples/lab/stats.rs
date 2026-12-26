use super::Dice;
use serde::{Deserialize, Serialize};

const Z: f32 = 1.96;
const RATING_SWEEPS: usize = 400;
const RATING_PRIOR: f64 = 0.5;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Estimate {
    pub value: f32,
    pub low: f32,
    pub high: f32,
}

impl Estimate {
    pub fn from_samples(value: f32, mut samples: Vec<f32>) -> Self {
        Self { value, low: quantile(&mut samples, 0.025), high: quantile(&mut samples, 0.975) }
    }

    pub fn unbiased_gain(value: f32, samples: Vec<f32>) -> Self {
        let typical = samples.iter().sum::<f32>() / samples.len() as f32;
        let raw = Self::from_samples(value, samples);
        let mirrored = |sample: f32| (2.0 * value - sample).max(0.0);
        Self { value: mirrored(typical), low: mirrored(raw.high), high: mirrored(raw.low) }
    }

    pub fn mean(values: &[f32]) -> Self {
        let n = values.len() as f32;
        let mean = values.iter().sum::<f32>() / n;
        let spread = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / (n - 1.0).max(1.0);
        let margin = Z * (spread / n).sqrt();
        Self { value: mean, low: mean - margin, high: mean + margin }
    }

    pub fn share(values: &[f32]) -> Self {
        let hedged = Self::mean(&[values, &[0.0, 1.0]].concat());
        let value = values.iter().sum::<f32>() / values.len() as f32;
        Self { value, low: hedged.low.max(0.0), high: hedged.high.min(1.0) }
    }

    pub fn wilson(wins: f32, games: f32) -> Self {
        let games = games.max(1.0);
        let share = wins / games;
        let shrink = 1.0 + Z * Z / games;
        let center = (share + Z * Z / (2.0 * games)) / shrink;
        let margin = Z * (share * (1.0 - share) / games + Z * Z / (4.0 * games * games)).sqrt() / shrink;
        Self { value: share, low: center - margin, high: center + margin }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.low <= other.high && other.low <= self.high
    }

    pub fn percent(&self) -> String {
        format!("{:.0}% [{:.0}..{:.0}]", self.value * 100.0, self.low * 100.0, self.high * 100.0)
    }
}

pub fn quantile(values: &mut [f32], q: f32) -> f32 {
    values.sort_by(f32::total_cmp);
    let at = q * (values.len() - 1) as f32;
    let (low, high) = (values[at.floor() as usize], values[at.ceil() as usize]);
    low + (high - low) * at.fract()
}

pub fn correlation(xs: &[f32], ys: &[f32]) -> f32 {
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (mx, my) = (mean(xs), mean(ys));
    let dot = |a: &[f32], ma: f32, b: &[f32], mb: f32| a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum::<f32>();
    dot(xs, mx, ys, my) / (dot(xs, mx, xs, mx) * dot(ys, my, ys, my)).sqrt()
}

pub fn ranks(values: &[f32]) -> Vec<f32> {
    values.iter().map(|v| values.iter().filter(|w| *w < v).count() as f32 + values.iter().filter(|w| *w == v).count() as f32 * 0.5).collect()
}

pub fn redraw(dice: &mut Dice, rounds: usize) -> Vec<usize> {
    (0..(rounds - 1).max(1)).map(|_| dice.below(rounds)).collect()
}

pub fn bradley_terry(scores: &[Vec<f64>]) -> Vec<f64> {
    let n = scores.len();
    let mut strength = vec![1.0; n];
    for _ in 0..RATING_SWEEPS {
        let next: Vec<f64> = (0..n)
            .map(|a| {
                let rivals = (0..n).filter(|&b| b != a);
                let won: f64 = rivals.clone().map(|b| scores[a][b]).sum::<f64>() + RATING_PRIOR * 0.5;
                let met: f64 = rivals.map(|b| 1.0 / (strength[a] + strength[b])).sum::<f64>() + RATING_PRIOR / (strength[a] + 1.0);
                won / met
            })
            .collect();
        strength = next;
    }
    strength
}

pub fn plackett_luce(rankings: &[Vec<usize>], n: usize) -> Vec<f64> {
    let mut strength = vec![1.0; n];
    for _ in 0..RATING_SWEEPS {
        let mut chosen = vec![RATING_PRIOR * 0.5; n];
        let mut exposed: Vec<f64> = strength.iter().map(|s| RATING_PRIOR / (s + 1.0)).collect();
        for ranking in rankings {
            for stage in 0..ranking.len() - 1 {
                let field = &ranking[stage..];
                let weight = 1.0 / field.iter().map(|&i| strength[i]).sum::<f64>();
                chosen[ranking[stage]] += 1.0;
                field.iter().for_each(|&i| exposed[i] += weight);
            }
        }
        strength = chosen.iter().zip(&exposed).map(|(c, e)| c / e).collect();
    }
    strength
}

pub fn solve(mut left: Vec<Vec<f64>>, mut right: Vec<f64>) -> Vec<f64> {
    let n = right.len();
    for pivot in 0..n {
        let best = (pivot..n).max_by(|&a, &b| left[a][pivot].abs().total_cmp(&left[b][pivot].abs())).unwrap();
        left.swap(pivot, best);
        right.swap(pivot, best);
        let row = left[pivot].clone();
        for other in (0..n).filter(|&other| other != pivot) {
            let factor = left[other][pivot] / row[pivot];
            left[other].iter_mut().zip(&row).for_each(|(x, r)| *x -= factor * r);
            right[other] -= factor * right[pivot];
        }
    }
    (0..n).map(|i| right[i] / left[i][i]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plackett_luce_recovers_known_strengths() {
        let truth = [4.0, 2.0, 1.0, 0.5];
        let mut dice = Dice(3);
        let rankings: Vec<Vec<usize>> = (0..4000)
            .map(|_| {
                let mut field = vec![0, 1, 2, 3];
                let mut ranking = Vec::new();
                while !field.is_empty() {
                    let mut ticket = dice.unit() * field.iter().map(|&i| truth[i]).sum::<f32>();
                    let winner = field.iter().position(|&i| {
                        ticket -= truth[i];
                        ticket < 0.0
                    });
                    ranking.push(field.remove(winner.unwrap_or(0)));
                }
                ranking
            })
            .collect();
        let fitted = plackett_luce(&rankings, 4);
        for i in 1..4 {
            let (ratio, wanted) = (fitted[0] / fitted[i], (truth[0] / truth[i]) as f64);
            assert!((ratio / wanted - 1.0).abs() < 0.15, "strength ratio {ratio} instead of {wanted}");
        }
    }

    #[test]
    fn a_share_admits_doubt_even_when_every_sample_agrees() {
        for value in [0.0, 0.5, 1.0] {
            let e = Estimate::share(&[value; 9]);
            assert!(e.low >= 0.0 && e.high <= 1.0 && e.low <= value && value <= e.high && e.high - e.low > 0.1, "{e:?}");
        }
    }

    #[test]
    fn the_best_of_many_equals_is_not_mistaken_for_an_edge() {
        let mut dice = Dice(12);
        let mut best_of = |centers: &[f32]| centers.iter().map(|c| c + dice.bell() * 0.05).fold(f32::MIN, f32::max);
        let seen = best_of(&[0.0; 18]);
        let centers: Vec<f32> = (0..18).map(|_| best_of(&[0.0])).collect();
        let naive = centers.iter().copied().fold(f32::MIN, f32::max);
        let gain = Estimate::unbiased_gain(naive, (0..400).map(|_| best_of(&centers)).collect());
        assert!(seen > 0.05 && gain.value < naive * 0.8 && gain.low <= gain.value && gain.value <= gain.high, "{seen} {naive} {gain:?}");
    }

    #[test]
    fn wilson_never_leaves_the_unit_interval_and_covers_the_share() {
        for (wins, games) in [(0.0, 6.0), (6.0, 6.0), (3.0, 6.0), (55.0, 100.0)] {
            let e = Estimate::wilson(wins, games);
            assert!(e.low >= -1e-6 && e.high <= 1.0 + 1e-6 && e.low <= e.value + 1e-6 && e.value <= e.high + 1e-6, "{e:?}");
        }
    }

    #[test]
    fn a_linear_system_is_solved_even_when_the_first_pivot_is_zero() {
        let x = solve(vec![vec![0.0, 2.0], vec![3.0, 1.0]], vec![4.0, 5.0]);
        assert!((x[0] - 1.0).abs() < 1e-9 && (x[1] - 2.0).abs() < 1e-9);
    }
}
