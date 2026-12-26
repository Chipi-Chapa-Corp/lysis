mod lab;
use lab::*;
use sim_core::*;
use std::collections::HashSet;
use std::f32::consts::PI;

const PACK: usize = 60;
const SURVIVORS: usize = 14;
const TRIALS: usize = 10;

#[derive(Clone)]
struct Mutant {
    fighter: Fighter,
    points: f32,
    fights: f32,
}

impl Mutant {
    fn new(fighter: Fighter) -> Self {
        Self { fighter, points: 0.0, fights: 0.0 }
    }

    fn rate(&self) -> f32 {
        (self.points + 1.0) / (self.fights + 2.0)
    }

    fn recipe(&self) -> Vec<u8> {
        let mut kinds: Vec<u8> = self.fighter.organs.iter().map(|o| o.0 as u8).collect();
        kinds.sort_unstable();
        kinds.dedup();
        kinds
    }

    fn describe(&self) -> String {
        let organs: Vec<String> = self.fighter.organs.iter().map(|(kind, at)| format!("{kind:?} {at:.1}")).collect();
        format!("stretch {:.2} [{}] {:?}", self.fighter.stretch, organs.join(", "), self.fighter.genes)
    }
}

fn organ(dice: &mut Dice) -> (OrganKind, f32) {
    let at = if dice.unit() < 0.35 { 0.0 } else { (dice.unit() * 2.0 - 1.0) * PI };
    (OrganKind::ALL[dice.below(OrganKind::COUNT)], at)
}

fn newborn(dice: &mut Dice) -> Fighter {
    let teacher = dice.below(N);
    let organs = (0..7).map(|i| if i == 1 { (OrganKind::Flagellum, PI) } else { organ(dice) }).collect();
    Fighter { organs, ..Fighter::new(teacher, 0.0, 1.0) }
}

fn child(dice: &mut Dice, mother: &Fighter, father: &Fighter) -> Fighter {
    let mut young = mother.clone();
    if dice.unit() < 0.3 {
        young.genes = core::array::from_fn(|g| if dice.unit() < 0.5 { mother.genes[g] } else { father.genes[g] });
    }
    for g in &mut young.genes {
        if dice.unit() < 0.3 {
            *g = (*g as f32 + dice.bell() * 18.0).clamp(0.0, 100.0) as u8;
        }
    }
    young.stretch = (young.stretch + dice.bell() * 0.08).clamp(ROUNDEST, LONGEST);
    for _ in 0..1 + dice.below(2) {
        let slot = dice.below(young.organs.len());
        match dice.below(4) {
            0 => young.organs[slot] = organ(dice),
            1 => young.organs[slot].1 += dice.bell() * 0.5,
            2 => young.organs.swap(slot, 0),
            _ => young.organs[slot] = young.organs[dice.below(slot + 1)],
        }
    }
    young
}

fn trial(seed: u64, mutant: &Fighter, build: usize, budget: f32) -> f32 {
    rematch(&Rules::CALM, seed, mutant, &Fighter::new(build, budget, 1.0)).score()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (budget, generations, salt): (f32, usize, u64) = (args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap());
    let mut dice = Dice(salt);
    let mut pack: Vec<Mutant> = (0..PACK).map(|_| Mutant::new(newborn(&mut dice))).collect();
    pack.extend((0..N).map(|b| Mutant::new(Fighter::new(b, 1000.0, 1.0))));
    pack.iter_mut().for_each(|m| m.fighter.budget = budget);
    for generation in 0..generations {
        let scores = parallel(pack.len() * TRIALS, |job| {
            let build = (job % TRIALS * 7 + job / TRIALS + generation * 5) % N;
            trial(salt * 1_000_003 + (generation * 9001 + job) as u64, &pack[job / TRIALS].fighter, build, budget)
        });
        for (m, scores) in pack.iter_mut().zip(scores.chunks(TRIALS)) {
            m.points += scores.iter().sum::<f32>();
            m.fights += TRIALS as f32;
        }
        pack.sort_by(|a, b| b.rate().total_cmp(&a.rate()));
        println!("generation {generation} best {:.0}% after {} fights  {}", pack[0].rate() * 100.0, pack[0].fights, pack[0].describe());
        let mut seen = HashSet::new();
        pack.retain(|m| seen.insert(m.recipe()));
        pack.truncate(SURVIVORS);
        while pack.len() < PACK {
            let [mother, father] = [0, 1].map(|_| dice.below(SURVIVORS));
            let young = child(&mut dice, &pack[mother].fighter, &pack[father].fighter);
            pack.push(Mutant::new(young));
        }
    }
    pack.truncate(8);
    let rounds = 4;
    let finals = parallel(pack.len() * N * rounds, |job| {
        let (who, build) = (job / (N * rounds), job % N);
        trial(77_000_000 + job as u64, &pack[who].fighter, build, budget)
    });
    println!("FINALS, {} fresh fights each", N * rounds);
    for (m, scores) in pack.iter().zip(finals.chunks(N * rounds)) {
        let weakest = (0..N).min_by(|a, b| {
            let versus = |build: usize| scores.iter().skip(build).step_by(N).sum::<f32>();
            versus(*a).total_cmp(&versus(*b))
        });
        println!("{:>3.0}%  {}  worst versus {}", scores.iter().sum::<f32>() / scores.len() as f32 * 100.0, m.describe(), BUILDS[weakest.unwrap()].name);
    }
}
