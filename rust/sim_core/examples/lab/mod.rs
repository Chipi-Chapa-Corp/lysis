#![allow(dead_code)]
pub mod breaker;
pub mod cheese;
pub mod ffa;
pub mod matrix;
pub mod nash;
pub mod pilots;
pub mod quality;
pub mod report;
pub mod skill;
pub mod stats;

pub use cheese::{cook, CHEESES};
pub use pilots::{Cockpit, Pilot, Reflexes};
use sim_core::ai::wishlist;
use sim_core::combat::Ledger;
use sim_core::*;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub const DT: f32 = 1.0 / 60.0;
pub const N: usize = BUILDS.len();
pub const RING: f32 = 22.0;
pub const DUEL_LASTS: f32 = 90.0;
pub const GOOD: f32 = 0.85;
const START_GAP: [f32; 2] = [14.0, 18.0];
const START_YAW: f32 = 0.5;
const COMEBACK_GAP: f32 = 0.25;
const CIRCLING_RANGE: f32 = 6.0;
const CIRCLING_SPEED: f32 = 3.0;
const CIRCLING_CALM: f32 = 1.0;
const PEERS: [i32; 2] = [-1, -2];

pub mod seeds {
    pub const DUELS: u64 = 1_000_000;
    pub const REAL_WATER: u64 = 2_000_000;
    pub const FFA: u64 = 3_000_000;
    pub const CHEESE: u64 = 4_000_000;
    pub const SKILL: u64 = 5_000_000;
    pub const SEARCH: u64 = 6_000_000;
    pub const VALIDATION: u64 = 7_000_000;
    pub const HOLDOUT: u64 = 8_000_000;
}

pub type Plan = Vec<(OrganKind, f32)>;
pub type Spending = [f32; OrganKind::COUNT];

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub real_water: bool,
    pub wilds: bool,
    pub cap: f32,
    pub stalemate: Option<f32>,
}

impl Rules {
    pub const CALM: Self = Self { real_water: false, wilds: false, cap: DUEL_LASTS, stalemate: None };
    pub const REAL: Self = Self { real_water: true, ..Self::CALM };
    pub const CALM_WITH_FOOD: Self = Self { wilds: true, ..Self::CALM };

    fn pool(&self, seed: u64, half: f32) -> WorldSim {
        let mut sim = WorldSim::new(seed, GameMode::Ffa);
        sim.fluid.calm_water = !self.real_water;
        sim.fluid.narrow(-half, half);
        if !self.wilds {
            sim.banish_wilds();
        }
        sim
    }
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub pilot: Pilot,
    pub build: usize,
    pub organs: Plan,
    pub genes: Genes,
    pub skill: f32,
    pub budget: f32,
    pub stretch: f32,
}

impl Fighter {
    pub fn new(build: usize, budget: f32, skill: f32) -> Self {
        let mut organs = BUILDS[build].plan.to_vec();
        let tail = organs.iter().position(|part| part.0 == OrganKind::Flagellum).unwrap();
        organs[..=tail].rotate_right(1);
        Self { pilot: Pilot::Bot, build, organs, genes: BUILDS[build].genes, skill, budget, stretch: 1.0 }
    }

    pub fn dress(&self, p: &mut PlayerCell, luck: &mut Dice) -> Spending {
        (p.build, p.genes, p.skill, p.dna, p.body.stretch) = (self.build, self.genes, self.skill, self.budget, self.stretch);
        (p.infancy, p.grace, p.genome.offer_timer) = (0.0, 0.0, f32::MAX);
        p.organs.clear();
        let mut spending = [0.0; OrganKind::COUNT];
        while let Some((kind, price)) = shop(p, &self.organs) {
            spending[kind as usize] += price;
        }
        p.dna = 0.0;
        for _ in 0..mutations_at(self.budget) {
            let useful = |m: &Mutation| !p.mutated(*m) && m.organ().is_none_or(|kind| p.organs.iter().any(|o| o.kind == kind));
            let pool: Vec<Mutation> = Mutation::ALL.into_iter().filter(useful).collect();
            p.genome.mutations.push(pool[luck.below(pool.len())]);
        }
        p.recompute_derived();
        (p.hp, p.energy) = (p.max_hp, p.max_energy);
        p.regrow_body();
        spending
    }

    fn hatch(&self, p: &mut PlayerCell) {
        (p.build, p.genes, p.skill, p.dna) = (self.build, self.genes, self.skill, 40.0);
        (p.infancy, p.grace) = (0.0, 2.0);
        p.organs.clear();
        for &(kind, at) in &self.organs[..2] {
            p.attach_or_upgrade_organ(kind, at);
        }
        if p.organs.iter().all(|o| o.kind != OrganKind::Flagellum) {
            p.attach_or_upgrade_organ(OrganKind::Flagellum, PI);
        }
        p.hp = p.max_hp;
    }
}

fn shop(p: &mut PlayerCell, plan: &[(OrganKind, f32)]) -> Option<(OrganKind, f32)> {
    wishlist(p, plan).into_iter().find_map(|(kind, at)| {
        let price = p.price(kind, at);
        let bought = price <= p.dna && p.attach_or_upgrade_organ(kind, at);
        p.dna -= if bought { price } else { 0.0 };
        bought.then_some((kind, price))
    })
}

pub fn mutations_at(budget: f32) -> usize {
    (budget >= 110.0) as usize + (budget >= 240.0) as usize
}

pub struct Bout {
    pub left: [f32; 2],
    pub seconds: f32,
    pub ledgers: [Ledger; 2],
    pub spending: [Spending; 2],
    pub circling: f32,
    pub separated: f32,
    pub trailed: Option<usize>,
}

impl Bout {
    pub fn decided(&self) -> bool {
        self.left.iter().any(|&hp| hp <= 0.0)
    }

    pub fn score(&self) -> f32 {
        match self.left {
            [a, b] if a > 0.0 && b > 0.0 || a == b => 0.5,
            [a, b] => (a > b) as u8 as f32,
        }
    }

    pub fn score_of(&self, seat: usize) -> f32 {
        if seat == 0 { self.score() } else { 1.0 - self.score() }
    }
}

pub struct Rematch(pub [Bout; 2]);

impl Rematch {
    pub fn score(&self) -> f32 {
        (self.0[0].score_of(0) + self.0[1].score_of(1)) * 0.5
    }
}

pub fn rematch(rules: &Rules, seed: u64, a: &Fighter, b: &Fighter) -> Rematch {
    Rematch([duel(rules, seed, [a, b]), duel(rules, seed, [b, a])])
}

pub fn duel(rules: &Rules, seed: u64, fighters: [&Fighter; 2]) -> Bout {
    let mut sim = rules.pool(seed, RING + 4.0);
    (sim.boss_timer, sim.happening_timer, sim.arena_radius) = (f32::MAX, f32::MAX, RING);
    let mut dice = Dice(seed);
    let (axis, gap, yaw) = (dice.unit() * TAU, dice.between(START_GAP), (dice.unit() - 0.5) * 2.0 * START_YAW);
    let mut spending = [[0.0; OrganKind::COUNT]; 2];
    for (i, fighter) in fighters.into_iter().enumerate() {
        sim.add_player(PEERS[i], fighter.pilot == Pilot::Bot, i as u8);
        let p = &mut sim.players[i];
        let side = axis + PI * i as f32;
        (p.depth, p.y, p.pos, p.heading) = (DepthLayer::Pelagic, 0.0, Vec2::from_angle(side) * (gap * 0.5), side + PI + yaw);
        spending[i] = fighter.dress(p, &mut dice);
    }
    sim.obstacles.retain(|o| o.pos.len() > o.radius + 13.0);
    let mut cockpit = Cockpit::new(seed, fighters.iter().zip(PEERS).map(|(f, peer)| (peer, f.pilot)).collect());
    let (mut hurt, mut last_blow, mut circling, mut separated, mut trailed, mut gave_up) = (0.0, 0.0, 0.0, 0.0, None, false);
    while sim.time < rules.cap && sim.players.iter().all(|p| p.alive) && !gave_up {
        sim.players.iter_mut().for_each(|p| p.dna = 0.0);
        cockpit.drive(&mut sim);
        sim.step(DT);
        sim.events.clear();
        let [a, b] = [&sim.players[0], &sim.players[1]];
        let taken = a.ledger.taken + b.ledger.taken;
        if taken > hurt {
            (hurt, last_blow) = (taken, sim.time);
        }
        let quiet = sim.time - last_blow;
        let (apart, slip) = (b.pos - a.pos, b.vel - a.vel);
        let along = apart.normalized();
        let orbit = slip.dot(along.perp()).abs();
        let level = (a.y - b.y).abs() < combat::LAYER_REACH;
        separated += if level { 0.0 } else { DT };
        if level && apart.len() < a.radius() + b.radius() + CIRCLING_RANGE && quiet > CIRCLING_CALM && orbit > CIRCLING_SPEED && orbit > 2.0 * slip.dot(along).abs() {
            circling += DT;
        }
        let lead = a.hp_ratio() - b.hp_ratio();
        if trailed.is_none() && lead.abs() >= COMEBACK_GAP {
            trailed = Some((lead > 0.0) as usize);
        }
        gave_up = rules.stalemate.is_some_and(|limit| quiet > limit);
    }
    let left = [0, 1].map(|i| if sim.players[i].alive { sim.players[i].hp / sim.players[i].max_hp } else { 0.0 });
    let ledgers = [0, 1].map(|i| sim.players[i].ledger.clone());
    Bout { left, seconds: sim.time, ledgers, spending, circling: circling / sim.time, separated: separated / sim.time, trailed }
}

pub fn brawl(rules: &Rules, seed: u64, crew: &[Fighter], seconds: f32) -> Vec<PlayerCell> {
    let mut sim = rules.pool(seed, WORLD_EXTENT);
    let peers: Vec<i32> = (0..crew.len()).map(|i| -1 - i as i32).collect();
    for (i, fighter) in crew.iter().enumerate() {
        sim.add_player(peers[i], fighter.pilot == Pilot::Bot, i as u8);
        fighter.hatch(&mut sim.players[i]);
    }
    let mut cockpit = Cockpit::new(seed, crew.iter().zip(&peers).map(|(f, peer)| (*peer, f.pilot)).collect());
    while sim.time < seconds {
        cockpit.drive(&mut sim);
        for (fighter, &peer) in crew.iter().zip(&peers).filter(|(f, _)| f.pilot != Pilot::Bot) {
            let p = sim.players.iter_mut().find(|p| p.peer_id == peer).unwrap();
            p.infancy = 0.0;
            let (kind, at) = wishlist(p, &fighter.organs)[0];
            sim.try_buy_organ(peer, kind, at);
        }
        sim.step(DT);
        sim.events.clear();
    }
    peers.iter().map(|peer| sim.players.iter().find(|p| p.peer_id == *peer).unwrap().clone()).collect()
}

pub fn parallel<T: Send>(jobs: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| loop {
                let job = next.fetch_add(1, Ordering::Relaxed);
                if job >= jobs {
                    break;
                }
                let result = work(job);
                done.lock().unwrap().push((job, result));
            });
        }
    });
    let mut all = done.into_inner().unwrap();
    all.sort_by_key(|(job, _)| *job);
    all.into_iter().map(|(_, result)| result).collect()
}

pub struct Dice(pub u64);

impl Dice {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, [low, high]: [f32; 2]) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f32) as usize
    }

    pub fn bell(&mut self) -> f32 {
        (0..6).map(|_| self.unit()).sum::<f32>() * 1.414 - 4.243
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dressed(fighter: &Fighter) -> (PlayerCell, Spending) {
        let mut cell = PlayerCell::new(1, true, 0, Vec2::ZERO, DepthLayer::Pelagic);
        let spending = fighter.dress(&mut cell, &mut Dice(5));
        (cell, spending)
    }

    #[test]
    fn a_budget_is_spent_until_nothing_on_the_plan_is_affordable() {
        for build in 0..N {
            for budget in [40.0, 80.0, 110.0, 160.0, 240.0] {
                let fighter = Fighter::new(build, budget, GOOD);
                let (cell, spending) = dressed(&fighter);
                let left = budget - spending.iter().sum::<f32>();
                let cheapest = fighter.organs.iter().map(|&(kind, at)| cell.price(kind, at)).fold(f32::MAX, f32::min);
                assert!(left >= 0.0 && left < cheapest, "{} at {budget}: {left} DNA left, cheapest offer {cheapest}", BUILDS[build].name);
                assert!(cell.organs.iter().any(|o| o.kind == OrganKind::Flagellum), "{} at {budget} cannot swim", BUILDS[build].name);
            }
        }
    }

    #[test]
    fn a_scripted_cell_starts_with_its_own_organs_and_no_newborn_shield() {
        let gunner = cook(&CHEESES[8], 80.0);
        let (cell, _) = dressed(&gunner);
        assert!(cell.organs.iter().all(|o| o.kind != OrganKind::Spike));
        assert_eq!((cell.infancy, cell.grace), (0.0, 0.0));
        let mut hatched = PlayerCell::new(1, false, 0, Vec2::ZERO, DepthLayer::Pelagic);
        gunner.hatch(&mut hatched);
        assert!(hatched.organs.iter().all(|o| o.kind != OrganKind::Spike));
        assert_eq!(hatched.infancy, 0.0);
    }

    #[test]
    fn identical_mirrors_do_not_favour_a_seat() {
        let wins = parallel(720, |job| {
            let fighter = Fighter::new(job % N, 110.0, GOOD);
            let bout = duel(&Rules { cap: 40.0, ..Rules::CALM }, job as u64 * 7919 + 1, [&fighter, &fighter]);
            (bout.left[0] - bout.left[1]).partial_cmp(&0.0).unwrap()
        });
        let ahead = |side| wins.iter().filter(|w| **w == side).count() as f32;
        let (first, second) = (ahead(std::cmp::Ordering::Greater), ahead(std::cmp::Ordering::Less));
        let share = first / (first + second);
        assert!(first + second > 400.0 && (share - 0.5).abs() < 0.06, "seat 0 comes out ahead in {:.1}% of {} mirrors", share * 100.0, first + second);
    }
}
