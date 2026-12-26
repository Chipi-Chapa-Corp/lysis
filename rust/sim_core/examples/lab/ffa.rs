use super::stats::{plackett_luce, Estimate};
use super::*;
use serde::{Deserialize, Serialize};

pub const CREW: usize = 6;
pub const MATCH_SECONDS: f32 = 200.0;
const STARTS: usize = 20;
const REPLICATES: usize = 200;

#[derive(Debug, Serialize, Deserialize)]
pub struct FfaReport {
    pub matches: usize,
    pub fewest_meetings: usize,
    pub builds: Vec<FfaLine>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FfaLine {
    pub name: String,
    pub beats_average: Estimate,
    pub kills: f32,
    pub deaths: f32,
    pub kill_share: f32,
    pub first_places: f32,
}

pub fn meetings(crews: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut met = vec![vec![0; N]; N];
    for crew in crews {
        for &a in crew {
            crew.iter().filter(|b| **b != a).for_each(|&b| met[a][b] += 1);
        }
    }
    met
}

pub fn schedule(rounds: usize, dice: &mut Dice) -> Vec<Vec<usize>> {
    let mut crews: Vec<Vec<usize>> = Vec::new();
    for _ in 0..rounds {
        let met = meetings(&crews);
        let crowding = |order: &[usize]| -> usize { order.chunks(CREW).flat_map(|crew| crew.iter().flat_map(|&a| crew.iter().map(move |&b| (a, b)))).map(|(a, b)| 1 << (2 * met[a][b])).sum() };
        let settled = (0..STARTS).map(|_| {
            let mut order: Vec<usize> = (0..N).collect();
            dice.shuffle(&mut order);
            let mut best = crowding(&order);
            while let Some((cost, a, b)) = matrix::pairs().into_iter().map(|(a, b)| {
                order.swap(a, b);
                let cost = crowding(&order);
                order.swap(a, b);
                (cost, a, b)
            }).min().filter(|swap| swap.0 < best) {
                order.swap(a, b);
                best = cost;
            }
            (best, order)
        });
        let (_, order) = settled.min().unwrap();
        crews.extend(order.chunks(CREW).map(<[usize]>::to_vec));
    }
    crews
}

pub fn run(rules: &Rules, rounds: usize) -> FfaReport {
    let crews = schedule(rounds, &mut Dice(seeds::FFA));
    let results = parallel(crews.len(), |job| {
        let fighters: Vec<Fighter> = crews[job].iter().map(|&b| Fighter::new(b, 0.0, GOOD)).collect();
        let cells = brawl(rules, seeds::FFA + job as u64, &fighters, MATCH_SECONDS);
        let mut table: Vec<(usize, f32, f32, f32)> =
            crews[job].iter().zip(&cells).map(|(&b, p)| (b, p.kills as f32, p.ledger.deaths as f32, p.ledger.total())).collect();
        table.sort_by(|a, b| (b.1 - b.2).total_cmp(&(a.1 - a.2)).then(b.3.total_cmp(&a.3)));
        table
    });
    let rankings: Vec<Vec<usize>> = results.iter().map(|table| table.iter().map(|line| line.0).collect()).collect();
    let chances = |rankings: &[Vec<usize>]| -> Vec<f32> {
        let strength = plackett_luce(rankings, N);
        let middle = (strength.iter().map(|s| s.ln()).sum::<f64>() / N as f64).exp();
        strength.iter().map(|s| (s / (s + middle)) as f32).collect()
    };
    let fitted = chances(&rankings);
    let replicates = parallel(REPLICATES, |k| {
        let mut dice = Dice(k as u64 * 17 + 3);
        chances(&rankings.iter().map(|_| rankings[dice.below(rankings.len())].clone()).collect::<Vec<_>>())
    });
    let builds = (0..N).map(|b| {
        let own: Vec<_> = results.iter().flatten().filter(|line| line.0 == b).collect();
        let (kills, deaths) = own.iter().fold((0.0, 0.0), |sum, line| (sum.0 + line.1, sum.1 + line.2));
        FfaLine {
            name: BUILDS[b].name.to_string(),
            beats_average: Estimate::from_samples(fitted[b], replicates.iter().map(|r| r[b]).collect()),
            kills: kills / own.len() as f32,
            deaths: deaths / own.len() as f32,
            kill_share: kills / (kills + deaths).max(1.0),
            first_places: rankings.iter().filter(|r| r[0] == b).count() as f32 / own.len() as f32,
        }
    });
    let met = meetings(&crews);
    let fewest_meetings = matrix::pairs().into_iter().map(|(a, b)| met[a][b]).min().unwrap();
    FfaReport { matches: crews.len(), fewest_meetings, builds: builds.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_of_builds_meets_and_everyone_plays_equally() {
        for rounds in [7, 10, 16] {
            let crews = schedule(rounds, &mut Dice(9));
            let met = meetings(&crews);
            let counts: Vec<usize> = matrix::pairs().into_iter().map(|(a, b)| met[a][b]).collect();
            assert!(counts.iter().all(|c| *c >= 1), "{} pairs never meet in {rounds} rounds", counts.iter().filter(|c| **c == 0).count());
            assert!((0..N).all(|b| crews.iter().filter(|crew| crew.contains(&b)).count() == rounds));
        }
    }
}
