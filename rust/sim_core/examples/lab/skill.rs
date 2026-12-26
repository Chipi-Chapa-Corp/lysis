use super::stats::Estimate;
use super::*;
use serde::{Deserialize, Serialize};

const HIGH_FLOOR: f32 = 0.45;
const LOW_GAIN: f32 = 0.10;

#[derive(Debug, Serialize, Deserialize)]
pub struct SkillReport {
    pub budget: f32,
    pub overall: SkillLine,
    pub builds: Vec<SkillLine>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SkillLine {
    pub name: String,
    pub floor_vs_human: Estimate,
    pub human_vs_human: Estimate,
    pub tactical_gain: Estimate,
    pub human_vs_slow: Estimate,
    pub ceiling_vs_human: Estimate,
    pub low_expression: bool,
    pub certain: bool,
}

pub fn run(rules: &Rules, budget: f32, rounds: usize) -> SkillReport {
    let panel = N * rounds;
    let as_played = |build: usize, pilot: Pilot| Fighter { pilot, ..Fighter::new(build, budget, 1.0) };
    let [ceiling, human, slow] = [Reflexes::CEILING, Reflexes::HUMAN, Reflexes::SLOW].map(Pilot::Mind);
    let scores = parallel(N * panel * 4, |job| {
        let (build, trial, seed) = (job / 4 / panel, job / 4 % panel, seeds::SKILL + (job / 4) as u64);
        let rival = as_played(trial % N, human);
        let mirror = trial < panel / 3;
        match job % 4 {
            0 => Some(rematch(rules, seed, &as_played(build, Pilot::Rusher), &rival).score()),
            1 => Some(rematch(rules, seed, &as_played(build, human), &rival).score()),
            2 => mirror.then(|| rematch(rules, seed, &as_played(build, human), &as_played(build, slow)).score()),
            _ => mirror.then(|| rematch(rules, seed, &as_played(build, ceiling), &as_played(build, human)).score()),
        }
    });
    let trials = scores.chunks(4).map(|s| (s[0].unwrap(), s[1].unwrap(), s[2].zip(s[3]))).collect::<Vec<_>>();
    let line = |name: &str, trials: &[(f32, f32, Option<(f32, f32)>)]| {
        let share = |values: Vec<f32>| Estimate::share(&values);
        let floor_vs_human = share(trials.iter().map(|t| t.0).collect());
        let tactical_gain = Estimate::mean(&trials.iter().map(|t| t.1 - t.0).collect::<Vec<_>>());
        SkillLine {
            name: name.to_string(),
            floor_vs_human,
            human_vs_human: share(trials.iter().map(|t| t.1).collect()),
            tactical_gain,
            human_vs_slow: share(trials.iter().filter_map(|t| t.2).map(|m| m.0).collect()),
            ceiling_vs_human: share(trials.iter().filter_map(|t| t.2).map(|m| m.1).collect()),
            low_expression: floor_vs_human.value >= HIGH_FLOOR || tactical_gain.value < LOW_GAIN,
            certain: floor_vs_human.low >= HIGH_FLOOR || tactical_gain.high < LOW_GAIN,
        }
    };
    let builds = trials.chunks(panel).enumerate().map(|(b, own)| line(BUILDS[b].name, own)).collect();
    SkillReport { budget, overall: line("whole roster", &trials), builds }
}
