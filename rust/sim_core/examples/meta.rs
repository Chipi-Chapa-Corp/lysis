mod lab;
use lab::breaker::{hunt, Effort};
use lab::matrix::{pairs, TierReport, TierRun};
use lab::report::{Report, Stage, WaterCheck};
use lab::stats::{correlation, ranks};
use lab::*;
use std::time::Instant;

const USAGE: &str = "meta full|duels|ffa|skill|breaker [--tiers 40,80,110,160,240] [--out report.json] [--label name] [--real-water] [--fast] [--rounds n] [--stalemate seconds]
meta compare before.json after.json";
const KEY_TIER: f32 = 110.0;
const CHEESE_TIERS: [f32; 3] = [80.0, 110.0, 160.0];
const SEARCH_PATIENCE: f32 = 25.0;

struct Options {
    tiers: Vec<f32>,
    out: Option<String>,
    label: String,
    fast: bool,
    rounds: Option<usize>,
    rules: Rules,
}

impl Options {
    fn read(args: &[String]) -> Self {
        let value = |flag: &str| args.iter().position(|a| a == flag).map(|at| args.get(at + 1).unwrap_or_else(|| panic!("{flag} needs a value\n{USAGE}")).as_str());
        let given = |flag: &str| args.iter().any(|a| a == flag);
        let base = if given("--real-water") { Rules::REAL } else { Rules::CALM };
        Self {
            tiers: value("--tiers").unwrap_or("40,80,110,160,240").split(',').map(|t| t.parse().unwrap()).collect(),
            out: value("--out").map(str::to_string),
            label: value("--label").unwrap_or("unnamed").to_string(),
            fast: given("--fast"),
            rounds: value("--rounds").map(|r| r.parse().unwrap()),
            rules: Rules { stalemate: value("--stalemate").map(|s| s.parse().unwrap()), ..base },
        }
    }

    fn effort(&self, thorough: usize, fast: usize) -> usize {
        self.rounds.unwrap_or(if self.fast { fast } else { thorough })
    }

    fn rounds_at(&self, tier: f32) -> usize {
        if tier == KEY_TIER { self.effort(3, 2) } else { self.effort(2, 2) }
    }
}

struct Session {
    options: Options,
    report: Report,
    clock: Instant,
}

impl Session {
    fn stage<T>(&mut self, name: &str, fights: impl Fn(&T) -> usize, work: impl FnOnce(&Options) -> T) -> T {
        let (clock, cpu) = (Instant::now(), cpu_seconds());
        let result = work(&self.options);
        self.report.fights += fights(&result);
        self.report.stages.push(Stage { name: name.to_string(), seconds: clock.elapsed().as_secs_f32(), cpu_seconds: cpu_seconds() - cpu });
        eprintln!("{name} done at {:.0} s", self.clock.elapsed().as_secs_f32());
        result
    }

    fn duels(&mut self) {
        let count = |runs: &Vec<TierRun>| runs.iter().map(|run| run.bouts().count()).sum();
        let runs = self.stage("duels", count, |o| o.tiers.iter().map(|&tier| matrix::run(&o.rules, tier, o.rounds_at(tier), seeds::DUELS + tier as u64 * 10_000)).collect());
        let games: Vec<&Rematch> = runs.iter().flat_map(|run| run.games.iter().flatten()).collect();
        let (tiers, organs, arms) = self.stage("analysis", |_| 0, |_| (runs.iter().map(TierRun::report).collect(), quality::organs(&games), quality::arms(&games)));
        (self.report.tiers, self.report.organs, self.report.arms) = (tiers, organs, Some(arms));
    }

    fn real_water(&mut self) {
        let calm = self.report.tiers.iter().find(|t| t.budget == KEY_TIER).unwrap_or_else(|| panic!("the real water check needs the {KEY_TIER} DNA tier"));
        let calm_scores = calm.scores.clone();
        let calm_reliability = reliability(calm);
        let run = self.stage("real water", |run: &TierRun| run.bouts().count(), |_| matrix::run(&Rules::REAL, KEY_TIER, 2, seeds::REAL_WATER));
        let tier = run.report();
        let upper = |scores: &[Vec<f64>]| pairs().into_iter().map(|(a, b)| scores[a][b] as f32).collect::<Vec<_>>();
        let rates = |scores: &[Vec<f64>]| scores.iter().map(|row| row.iter().sum::<f64>() as f32).collect::<Vec<_>>();
        let (calm_rates, real_rates) = (rates(&calm_scores), rates(&tier.scores));
        self.report.real_water = Some(WaterCheck {
            build_correlation: correlation(&calm_rates, &real_rates),
            build_rank_correlation: correlation(&ranks(&calm_rates), &ranks(&real_rates)),
            pair_correlation: correlation(&upper(&calm_scores), &upper(&tier.scores)),
            calm_pair_reliability: calm_reliability,
            real_pair_reliability: reliability(&tier),
            tier,
        });
    }

    fn ffa(&mut self) {
        let ffa = self.stage("ffa", |r: &ffa::FfaReport| r.matches, |o| ffa::run(&Rules { wilds: true, ..o.rules }, o.effort(12, 8)));
        self.report.ffa = Some(ffa);
    }

    fn cheese(&mut self) {
        let rounds = 1;
        let lines = self.stage("cheese", |_| CHEESES.len() * CHEESE_TIERS.len() * N * rounds * 2, |o| cheese::battery(&o.rules, &CHEESES, &CHEESE_TIERS, rounds));
        (self.report.cheese_tiers, self.report.cheese) = (CHEESE_TIERS.to_vec(), lines);
    }

    fn breaker(&mut self, budget: f32) {
        let mixture = match self.report.tiers.iter().find(|t| t.budget == budget) {
            Some(tier) => tier.builds.iter().map(|b| b.nash_share.value as f64).collect::<Vec<_>>(),
            None => {
                let run = self.stage("roster", |run: &TierRun| run.bouts().count(), |o| matrix::run(&o.rules, budget, o.rounds_at(budget), seeds::DUELS + budget as u64 * 10_000));
                let tier = run.report();
                let mixture = tier.builds.iter().map(|b| b.nash_share.value as f64).collect();
                self.report.tiers.push(tier);
                mixture
            }
        };
        let found = self.stage("breaker", |b: &breaker::BreakerReport| b.search_fights + b.holdout_fights, |o| {
            let effort = Effort { patience: SEARCH_PATIENCE, generations: o.effort(5, 3), validation: 16, holdout: 100 };
            hunt(&o.rules, &mixture, budget, &effort)
        });
        self.report.breakers.push(found);
    }

    fn skill(&mut self, budget: f32) {
        let skill = self.stage("skill", |_| N * N * 3 * 2, |o| skill::run(&o.rules, budget, 1));
        self.report.skill = Some(skill);
    }

    fn finish(mut self) {
        let report = &mut self.report;
        report.wall_seconds = self.clock.elapsed().as_secs_f32();
        report.cpu_seconds = cpu_seconds();
        report.fights_per_second = report.fights as f32 / report.wall_seconds;
        report.threads = std::thread::available_parallelism().unwrap().get();
        report.print();
        if let Some(path) = &self.options.out {
            std::fs::write(path, serde_json::to_string_pretty(report).unwrap()).unwrap();
            println!("\nsaved to {path}");
        }
    }
}

fn cpu_seconds() -> f32 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let ticks: Vec<f32> = stat.rsplit(')').next().unwrap().split_whitespace().skip(11).take(2).map(|t| t.parse().unwrap()).collect();
    ticks.iter().sum::<f32>() / 100.0
}

fn reliability(tier: &TierReport) -> f32 {
    ((1.0 - tier.noise_share) as f32).max(0.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = args.split_first().unwrap_or_else(|| panic!("{USAGE}"));
    if command == "compare" {
        let load = |path: &String| -> Report { serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap() };
        return load(&rest[0]).compare(&load(&rest[1]));
    }
    let options = Options::read(rest);
    let report = Report { label: options.label.clone(), ..Report::default() };
    let chosen = rest.iter().any(|a| a == "--tiers");
    let focus = if chosen { options.tiers.clone() } else { vec![KEY_TIER] };
    let mut session = Session { options, report, clock: Instant::now() };
    match command.as_str() {
        "full" => {
            session.duels();
            session.real_water();
            session.ffa();
            session.cheese();
            session.breaker(KEY_TIER);
            session.skill(KEY_TIER);
        }
        "duels" => session.duels(),
        "ffa" => session.ffa(),
        "skill" => session.skill(focus[0]),
        "breaker" => {
            session.cheese();
            focus.into_iter().for_each(|budget| session.breaker(budget));
        }
        _ => panic!("{USAGE}"),
    }
    session.finish();
}
