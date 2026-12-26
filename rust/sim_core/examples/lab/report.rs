use super::breaker::BreakerReport;
use super::ffa::FfaReport;
use super::matrix::TierReport;
use super::quality::{ArmSplit, OrganLine};
use super::skill::SkillReport;
use super::stats::Estimate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub label: String,
    pub wall_seconds: f32,
    pub cpu_seconds: f32,
    pub fights: usize,
    pub fights_per_second: f32,
    pub threads: usize,
    pub stages: Vec<Stage>,
    pub tiers: Vec<TierReport>,
    pub real_water: Option<WaterCheck>,
    pub ffa: Option<FfaReport>,
    pub cheese_tiers: Vec<f32>,
    pub cheese: Vec<CheeseLine>,
    pub breakers: Vec<BreakerReport>,
    pub skill: Option<SkillReport>,
    pub organs: Vec<OrganLine>,
    pub arms: Option<ArmSplit>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Stage {
    pub name: String,
    pub seconds: f32,
    pub cpu_seconds: f32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WaterCheck {
    pub build_correlation: f32,
    pub build_rank_correlation: f32,
    pub pair_correlation: f32,
    pub calm_pair_reliability: f32,
    pub real_pair_reliability: f32,
    pub tier: TierReport,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CheeseLine {
    pub name: String,
    pub score: Vec<Estimate>,
    pub timeouts: Vec<f32>,
}

impl Report {
    pub fn print(&self) {
        println!("=== {} | {} fights in {:.0} s on {} threads, {:.0} fights/s, {:.0} CPU s ({:.1} threads busy)", self.label, self.fights, self.wall_seconds, self.threads, self.fights_per_second, self.cpu_seconds, self.cpu_seconds / self.wall_seconds);
        println!("{}", self.stages.iter().map(|s| format!("{} {:.0}s ({:.0} CPU s)", s.name, s.seconds, s.cpu_seconds)).collect::<Vec<_>>().join(" | "));
        self.tiers.iter().for_each(TierReport::print);
        self.print_builds();
        if let Some(check) = &self.real_water {
            println!("\nREAL WATER at {:.0} DNA against calm", check.tier.budget);
            println!("  build winrate r {:.2}, rank r {:.2} | pair score r {:.2} (reliability: calm {:.2}, real {:.2})", check.build_correlation, check.build_rank_correlation, check.pair_correlation, check.calm_pair_reliability, check.real_pair_reliability);
            check.tier.print();
        }
        self.ffa.iter().for_each(FfaReport::print);
        if !self.cheese.is_empty() {
            println!("\nCHEESE battery against the whole roster at {:?} DNA: score, timeouts", self.cheese_tiers);
            for line in &self.cheese {
                let cells = line.score.iter().zip(&line.timeouts).map(|(s, t)| format!("{:>14} {:>3.0}% t/o", s.percent(), t * 100.0));
                println!("  {:<22} {}", line.name, cells.collect::<Vec<_>>().join("  "));
            }
        }
        self.breakers.iter().for_each(BreakerReport::print);
        self.skill.iter().for_each(SkillReport::print);
        if !self.organs.is_empty() {
            println!("\nORGANS over all tiers: winrate points per 10 DNA moved from the average organ into this one, damage per 10 DNA");
            for o in &self.organs {
                let slope = |v: f32| format!("{:+.1}", v * 100.0);
                let damage = o.damage_per_ten_dna.map_or("-".to_string(), |d| format!("{d:.1}"));
                println!("  {:<10} {:>5} [{}..{}]  damage {:>5}  mean {:>4.0} DNA", o.name, slope(o.winrate_per_ten_dna.value), slope(o.winrate_per_ten_dna.low), slope(o.winrate_per_ten_dna.high), damage, o.mean_dna);
            }
        }
        if let Some(arms) = &self.arms {
            println!("  arms per fight: bare fist {:.1} damage, held tool {:.1} ({:.0}% from tools)", arms.bare_arm_damage, arms.mounted_arm_damage, arms.mounted_share * 100.0);
        }
    }

    fn print_builds(&self) {
        let Some(first) = self.tiers.first() else { return };
        println!("\nBUILD score by tier (Nash share), then the worst matchup averaged over the tiers");
        println!("  {:<14}{}", "", self.tiers.iter().map(|t| format!("{:>14.0}", t.budget)).collect::<String>());
        for (b, build) in first.builds.iter().enumerate() {
            let lines: Vec<_> = self.tiers.iter().map(|t| &t.builds[b]).collect();
            let against = |foe: usize| self.tiers.iter().map(|t| t.scores[b][foe]).sum::<f64>() / self.tiers.len() as f64;
            let (worst, score) = (0..first.builds.len()).map(|foe| (foe, against(foe))).min_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
            let cells: String = lines.iter().map(|l| format!("{:>8.0}% ({:>2.0})", l.score.value * 100.0, l.nash_share.value * 100.0)).collect();
            println!("  {:<14}{cells}   {:.0}% vs {}", build.name, score * 100.0, first.builds[worst].name);
        }
    }

    pub fn compare(&self, after: &Self) {
        println!("{} -> {}   (* marks a change beyond both intervals)", self.label, after.label);
        let row = |name: String, old: &Estimate, new: &Estimate, scale: f32| {
            let mark = if old.overlaps(new) { "" } else { "*" };
            println!("  {name:<44} {:>7.1} -> {:>7.1}  {:>+6.1} {mark}", old.value * scale, new.value * scale, (new.value - old.value) * scale);
        };
        for (old, new) in self.tiers.iter().filter_map(|old| after.tiers.iter().find(|new| new.budget == old.budget).map(|new| (old, new))) {
            println!("TIER {:.0}", old.budget);
            row("effective builds".into(), &old.diversity, &new.diversity, 1.0);
            row("Nash support".into(), &old.support, &new.support, 1.0);
            row("best reply gain over uniform, %".into(), &old.gain_over_uniform, &new.gain_over_uniform, 100.0);
            row("timeouts, %".into(), &old.quality.timeouts, &new.quality.timeouts, 100.0);
            row("comebacks, %".into(), &old.quality.comebacks, &new.quality.comebacks, 100.0);
            for (name, old, new) in [
                ("toxic matchups expected, %", old.toxic_expected * 100.0, new.toxic_expected * 100.0),
                ("transitivity, %", old.transitivity * 100.0, new.transitivity * 100.0),
                ("median kill, s", old.quality.kill_seconds[1] as f64, new.quality.kill_seconds[1] as f64),
                ("circling, %", old.quality.circling as f64 * 100.0, new.quality.circling as f64 * 100.0),
            ] {
                println!("  {name:<44} {old:>7.1} -> {new:>7.1}  {:>+6.1}", new - old);
            }
            for build in &old.builds {
                let twin = new.builds.iter().find(|b| b.name == build.name);
                if let Some(twin) = twin.filter(|twin| !twin.score.overlaps(&build.score)) {
                    row(format!("{} score, %", build.name), &build.score, &twin.score, 100.0);
                }
            }
        }
        for (old, new) in self.breakers.iter().filter_map(|old| after.breakers.iter().find(|new| new.budget == old.budget).map(|new| (old, new))) {
            row(format!("OPEN-META EXPLOITABILITY at {:.0}, %", old.budget), &old.exploitability, &new.exploitability, 100.0);
        }
        for (old, new) in self.cheese.iter().filter_map(|old| after.cheese.iter().find(|new| new.name == old.name).map(|new| (old, new))) {
            for (tier, budget) in self.cheese_tiers.iter().enumerate() {
                if let Some(twin) = after.cheese_tiers.iter().position(|b| b == budget) {
                    row(format!("cheese {} at {budget:.0}, %", old.name), &old.score[tier], &new.score[twin], 100.0);
                }
            }
        }
        if let (Some(old), Some(new)) = (&self.skill, &after.skill) {
            println!("SKILL");
            row("floor against human, %".into(), &old.overall.floor_vs_human, &new.overall.floor_vs_human, 100.0);
            row("human against slow, %".into(), &old.overall.human_vs_slow, &new.overall.human_vs_slow, 100.0);
            row("ceiling against human, %".into(), &old.overall.ceiling_vs_human, &new.overall.ceiling_vs_human, 100.0);
        }
        if let (Some(old), Some(new)) = (&self.ffa, &after.ffa) {
            println!("FREE FOR ALL, chance to outrank an average cell");
            for (old, new) in old.builds.iter().zip(&new.builds) {
                row(format!("{}, %", old.name), &old.beats_average, &new.beats_average, 100.0);
            }
        }
    }
}

impl TierReport {
    fn print(&self) {
        let by_score = |a: &&super::matrix::BuildLine, b: &&super::matrix::BuildLine| a.score.value.total_cmp(&b.score.value);
        let (best, worst) = (self.builds.iter().max_by(by_score).unwrap(), self.builds.iter().min_by(by_score).unwrap());
        let q = &self.quality;
        let span = |e: &Estimate, scale: f32| format!("{:.1} [{:.1}..{:.1}]", e.value * scale, e.low * scale, e.high * scale);
        println!("\nTIER {:.0} DNA | {} fights, {} paired seeds per matchup | seat 0 wins {}", self.budget, self.fights, self.rounds, self.first_seat.percent());
        println!("  best {} {} | worst {} {}", best.name, best.score.percent(), worst.name, worst.score.percent());
        println!("  Nash: support {} | effective builds {} | best reply over uniform {}% | over a resampled Nash {}%", span(&self.support, 1.0), span(&self.diversity, 1.0), span(&self.gain_over_uniform, 100.0), span(&self.gain_over_nash, 100.0));
        println!("  exploitable by {:.4}% (regret matching), {:.3}% (replicator) | toxic matchups {:.0}% seen, {:.0}% after removing noise | transitivity R2 {:.2} raw, {:.2} after removing noise", self.solver_gain * 100.0, self.replicator_gain * 100.0, self.toxic_observed * 100.0, self.toxic_expected * 100.0, self.transitivity_observed, self.transitivity);
        println!(
            "  kills at {:.0}/{:.0}/{:.0} s (p10/p50/p90) | timeouts {} | time circling {:.0}%, on separate layers {:.0}% | comebacks {} | {:.0} damage each",
            q.kill_seconds[0], q.kill_seconds[1], q.kill_seconds[2], q.timeouts.percent(), q.circling * 100.0, q.separated * 100.0, q.comebacks.percent(), q.damage
        );
    }
}

impl FfaReport {
    fn print(&self) {
        println!("\nFREE FOR ALL | {} matches of 6 cells, every pair met at least {} times", self.matches, self.fewest_meetings);
        let mut lines: Vec<_> = self.builds.iter().collect();
        lines.sort_by(|a, b| b.beats_average.value.total_cmp(&a.beats_average.value));
        for l in lines {
            println!("  {:<14} outranks an average cell {:>14} | {:.1} kills {:.1} deaths, share {:.0}%, first {:.0}%", l.name, l.beats_average.percent(), l.kills, l.deaths, l.kill_share * 100.0, l.first_places * 100.0);
        }
    }
}

impl BreakerReport {
    fn print(&self) {
        println!("\nMETA BREAKER at {:.0} DNA | {} builds tried in {} fights, {} niches", self.budget, self.searched_builds, self.search_fights, self.niches);
        println!("  OPEN-META EXPLOITABILITY {:+.0} points [{:+.0}..{:+.0}] over Nash; holdout winrate {} on {} fresh fights", self.exploitability.value * 100.0, self.exploitability.low * 100.0, self.exploitability.high * 100.0, self.holdout.percent(), self.holdout_fights);
        println!("  recipe ({} pilot, stretch {:.2}): {}", self.champion.pilot, self.champion.stretch, self.champion.parts.join(", "));
        println!("  genes {:?}", self.champion.genes);
        println!("  against {}", self.versus.iter().map(|(name, score)| format!("{name} {:.0}%", score * 100.0)).collect::<Vec<_>>().join(", "));
        for r in &self.runners_up {
            println!("  runner-up {:.0}% ({}): {}", r.score * 100.0, r.pilot, r.parts.join(", "));
        }
    }
}

impl SkillReport {
    fn print(&self) {
        println!("\nSKILL at {:.0} DNA | delay: ceiling 0 ms, human 217 ms, slow 350 ms; floor holds W and mashes", self.budget);
        println!("  {:<14} {:>15} {:>15} {:>15} {:>15} {:>15}", "build", "floor v human", "human v human", "tactical gain", "human v slow", "ceiling v human");
        for l in std::iter::once(&self.overall).chain(&self.builds) {
            let cells = [&l.floor_vs_human, &l.human_vs_human, &l.tactical_gain, &l.human_vs_slow, &l.ceiling_vs_human].map(Estimate::percent);
            println!("  {:<14} {}{}", l.name, cells.map(|c| format!("{c:>15}")).join(" "), match (l.low_expression, l.certain) {
                (true, true) => "  LOW SKILL EXPRESSION",
                (true, false) => "  low skill expression?",
                _ => "",
            });
        }
    }
}
