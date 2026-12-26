use super::stats::{quantile, solve, Estimate};
use super::*;
use serde::{Deserialize, Serialize};

const REPLICATES: usize = 200;
const RIDGE: f64 = 1.0;
const DNA_STEP: f32 = 10.0;

#[derive(Debug, Serialize, Deserialize)]
pub struct Quality {
    pub fights: usize,
    pub kill_seconds: [f32; 3],
    pub timeouts: Estimate,
    pub circling: f32,
    pub separated: f32,
    pub comebacks: Estimate,
    pub damage: f32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OrganLine {
    pub name: String,
    pub winrate_per_ten_dna: Estimate,
    pub damage_per_ten_dna: Option<f32>,
    pub mean_dna: f32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArmSplit {
    pub bare_arm_damage: f32,
    pub mounted_arm_damage: f32,
    pub mounted_share: f32,
}

impl Quality {
    pub fn of<'a>(bouts: impl Iterator<Item = &'a Bout>) -> Self {
        let bouts: Vec<&Bout> = bouts.collect();
        let count = bouts.len() as f32;
        let mean = |of: &dyn Fn(&Bout) -> f32| bouts.iter().map(|b| of(b)).sum::<f32>() / count;
        let mut kills: Vec<f32> = bouts.iter().filter(|b| b.decided()).map(|b| b.seconds).collect();
        let chased: Vec<&&Bout> = bouts.iter().filter(|b| b.score() != 0.5 && b.trailed.is_some()).collect();
        let turned = chased.iter().filter(|b| b.score_of(b.trailed.unwrap()) == 1.0).count();
        Self {
            fights: bouts.len(),
            kill_seconds: [0.1, 0.5, 0.9].map(|q| quantile(&mut kills, q)),
            timeouts: Estimate::wilson(count - kills.len() as f32, count),
            circling: mean(&|b| b.circling),
            separated: mean(&|b| b.separated),
            comebacks: Estimate::wilson(turned as f32, chased.len() as f32),
            damage: mean(&|b| (b.ledgers[0].total() + b.ledgers[1].total()) * 0.5),
        }
    }
}

fn harm_of(kind: OrganKind, ledger: &combat::Ledger) -> Option<f32> {
    let harm = match kind {
        OrganKind::Spike => Harm::Pierce,
        OrganKind::Mandible => Harm::Bite,
        OrganKind::Toxin => Harm::Venom,
        OrganKind::Shock => Harm::Shock,
        OrganKind::Needler => Harm::Dart,
        OrganKind::Vacuole => Harm::Blast,
        OrganKind::Sucker => Harm::Drain,
        OrganKind::Limb => return Some(ledger.by_fist + ledger.by_held_tool),
        _ => return None,
    };
    Some(ledger.dealt[harm as usize])
}

pub fn organs(games: &[&Rematch]) -> Vec<OrganLine> {
    let edges = |bout: &Bout| -> Vec<f64> { (0..OrganKind::COUNT).map(|k| ((bout.spending[0][k] - bout.spending[1][k]) / DNA_STEP) as f64).collect() };
    let samples: Vec<(Vec<f64>, f64)> = games.iter().map(|r| (edges(&r.0[0]), r.score() as f64 - 0.5)).collect();
    let fit = |picks: &mut dyn Iterator<Item = usize>| {
        let mut left = vec![vec![0.0; OrganKind::COUNT]; OrganKind::COUNT];
        let mut right = vec![0.0; OrganKind::COUNT];
        (0..OrganKind::COUNT).for_each(|k| left[k][k] = RIDGE);
        for (x, y) in picks.map(|i| &samples[i]) {
            for (row, xi) in x.iter().enumerate().filter(|(_, xi)| **xi != 0.0) {
                left[row].iter_mut().zip(x).for_each(|(cell, xj)| *cell += xi * xj);
                right[row] += xi * y;
            }
        }
        solve(left, right)
    };
    let bouts: Vec<&Bout> = games.iter().flat_map(|r| &r.0).collect();
    let invested = OrganKind::ALL.map(|kind| bouts.iter().map(|b| b.spending[0][kind as usize]).sum::<f32>() as f64);
    let relative = |slopes: Vec<f64>| {
        let average = slopes.iter().zip(invested).map(|(s, dna)| s * dna).sum::<f64>() / invested.iter().sum::<f64>();
        slopes.into_iter().map(|s| s - average).collect::<Vec<_>>()
    };
    let slopes = relative(fit(&mut (0..samples.len())));
    let replicates = parallel(REPLICATES, |k| {
        let mut dice = Dice(k as u64 * 31 + 7);
        relative(fit(&mut (0..samples.len()).map(|_| dice.below(samples.len()))))
    });
    let sum = |of: &dyn Fn(&Bout, usize) -> f32| bouts.iter().map(|b| of(b, 0) + of(b, 1)).sum::<f32>();
    let line = |kind: OrganKind| {
        let k = kind as usize;
        let dna = sum(&|b, i| b.spending[i][k]);
        let deals = harm_of(kind, &bouts[0].ledgers[0]).is_some();
        OrganLine {
            name: format!("{kind:?}"),
            winrate_per_ten_dna: Estimate::from_samples(slopes[k] as f32, replicates.iter().map(|r| r[k] as f32).collect()),
            damage_per_ten_dna: deals.then(|| sum(&|b, i| harm_of(kind, &b.ledgers[i]).unwrap()) / dna * DNA_STEP),
            mean_dna: dna / (bouts.len() * 2) as f32,
        }
    };
    OrganKind::ALL.into_iter().map(line).collect()
}

pub fn arms(games: &[&Rematch]) -> ArmSplit {
    let armed = games.iter().flat_map(|r| &r.0).flat_map(|b| b.ledgers.iter().zip(&b.spending)).filter(|(_, dna)| dna[OrganKind::Limb as usize] > 0.0);
    let (fist, tool, count) = armed.fold((0.0, 0.0, 0.0), |sum, (l, _)| (sum.0 + l.by_fist, sum.1 + l.by_held_tool, sum.2 + 1.0));
    ArmSplit { bare_arm_damage: fist / count, mounted_arm_damage: tool / count, mounted_share: tool / (fist + tool) }
}
