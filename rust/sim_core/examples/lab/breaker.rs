use super::stats::Estimate;
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const LITTER: usize = 44;
const RETRIED: usize = 12;
const TRIALS: usize = 4;
const FINALISTS: usize = 12;
const SCRIPTED: [Pilot; 6] = [Pilot::Rusher, Pilot::Turret, Pilot::Spinner(0.4), Pilot::Spinner(0.0), Pilot::Kiter, Pilot::Tapper];
const FEWEST_PARTS: usize = 2;

#[derive(Debug, Serialize, Deserialize)]
pub struct BreakerReport {
    pub budget: f32,
    pub searched_builds: usize,
    pub niches: usize,
    pub search_fights: usize,
    pub champion: Recipe,
    pub holdout: Estimate,
    pub exploitability: Estimate,
    pub holdout_fights: usize,
    pub versus: Vec<(String, f32)>,
    pub runners_up: Vec<Recipe>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub score: f32,
    pub pilot: String,
    pub parts: Vec<String>,
    pub plan: Vec<(String, f32)>,
    pub stretch: f32,
    pub genes: Vec<u8>,
}

type Niche = (usize, usize, bool);

#[derive(Clone)]
struct Challenger {
    fighter: Fighter,
    points: f32,
    trials: f32,
}

impl Challenger {
    fn new(fighter: Fighter) -> Self {
        Self { fighter, points: 0.0, trials: 0.0 }
    }

    fn rate(&self) -> f32 {
        (self.points + 1.0) / (self.trials + 2.0)
    }

    fn niche(&self) -> Niche {
        let (_, spending) = fitted(&self.fighter);
        let weapons = OrganKind::ALL.into_iter().filter(|k| k.is_weapon()).map(|k| k as usize);
        let main = weapons.max_by(|a, b| spending[*a].total_cmp(&spending[*b])).unwrap();
        let plates = (spending[OrganKind::Armor as usize] / OrganKind::Armor.dna_cost()) as usize;
        (main, plates.min(2), self.fighter.pilot == Pilot::Bot)
    }

    fn recipe(&self, score: f32) -> Recipe {
        let (cell, _) = fitted(&self.fighter);
        let f = &self.fighter;
        Recipe {
            score,
            pilot: format!("{:?}", f.pilot),
            parts: cell.organs.iter().map(|o| format!("{:?} L{} at {:+.0}°", o.kind, o.level, o.angle_offset.to_degrees())).collect(),
            plan: f.organs.iter().map(|(kind, at)| (format!("{kind:?}"), *at)).collect(),
            stretch: f.stretch,
            genes: f.genes.to_vec(),
        }
    }
}

fn fitted(fighter: &Fighter) -> (PlayerCell, Spending) {
    let mut cell = PlayerCell::new(1, true, 0, Vec2::ZERO, DepthLayer::Pelagic);
    let spending = fighter.dress(&mut cell, &mut Dice(1));
    (cell, spending)
}

fn organ(dice: &mut Dice) -> (OrganKind, f32) {
    let at = if dice.unit() < 0.35 { 0.0 } else { dice.between([-PI, PI]) };
    (OrganKind::ALL[dice.below(OrganKind::COUNT)], at)
}

fn newborn(dice: &mut Dice, budget: f32) -> Fighter {
    let mut organs = vec![organ(dice), (OrganKind::Flagellum, PI)];
    organs.extend((0..3 + dice.below(6)).map(|_| organ(dice)));
    Fighter { organs, ..Fighter::new(dice.below(N), budget, GOOD) }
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
    if dice.unit() < 0.08 {
        young.pilot = if mother.pilot == Pilot::Bot { SCRIPTED[dice.below(SCRIPTED.len())] } else { Pilot::Bot };
    }
    young.stretch = (young.stretch + dice.bell() * 0.08).clamp(ROUNDEST, LONGEST);
    for _ in 0..1 + dice.below(2) {
        let slot = dice.below(young.organs.len());
        match dice.below(7) {
            0 => young.organs[slot] = organ(dice),
            1 => young.organs[slot].1 += dice.bell() * 0.5,
            2 => young.organs.swap(slot, 0),
            3 if young.organs.len() < MAX_ORGANS => young.organs.push(organ(dice)),
            4 if young.organs.len() > FEWEST_PARTS => drop(young.organs.remove(slot)),
            5 if young.organs.len() < MAX_ORGANS => {
                let tool = young.organs[slot];
                young.organs.insert(slot + 1, (OrganKind::Limb, tool.1));
            }
            _ => young.organs[slot] = father.organs[dice.below(father.organs.len())],
        }
    }
    young
}

struct Field<'a> {
    rules: &'a Rules,
    mixture: &'a [f64],
    budget: f32,
}

impl Field<'_> {
    fn rivals(&self, count: usize, dice: &mut Dice) -> Vec<usize> {
        let start = dice.unit() as f64;
        let pick = |k: usize| {
            let mut ticket = (k as f64 + start) / count as f64;
            let found = self.mixture.iter().position(|p| {
                ticket -= p;
                ticket < 0.0
            });
            found.unwrap_or_else(|| (0..N).max_by(|a, b| self.mixture[*a].total_cmp(&self.mixture[*b])).unwrap())
        };
        (0..count).map(pick).collect()
    }

    fn trial(&self, fighters: &[&Fighter], rivals: &[usize], seeds: u64) -> Vec<Vec<f32>> {
        let scores = parallel(fighters.len() * rivals.len(), |job| {
            let k = job % rivals.len();
            rematch(self.rules, seeds + k as u64, fighters[job / rivals.len()], &Fighter::new(rivals[k], self.budget, GOOD)).score()
        });
        scores.chunks(rivals.len()).map(<[f32]>::to_vec).collect()
    }
}

pub struct Effort {
    pub patience: f32,
    pub generations: usize,
    pub validation: usize,
    pub holdout: usize,
}

pub fn hunt(rules: &Rules, mixture: &[f64], budget: f32, effort: &Effort) -> BreakerReport {
    let hasty = Rules { stalemate: Some(effort.patience), ..*rules };
    let (scout, field) = (Field { rules: &hasty, mixture, budget }, Field { rules, mixture, budget });
    let salt = budget as u64 * 1_000;
    let mut dice = Dice(seeds::SEARCH + salt);
    let mut archive: HashMap<Niche, Challenger> = HashMap::new();
    let mut founders: Vec<Fighter> = (0..N).map(|b| Fighter::new(b, budget, GOOD)).collect();
    founders.extend(CHEESES.iter().map(|recipe| Fighter { skill: GOOD, ..cook(recipe, budget) }));
    founders.extend((founders.len()..LITTER + RETRIED).map(|_| newborn(&mut dice, budget)));
    let mut litter: Vec<Challenger> = founders.into_iter().map(Challenger::new).collect();
    let (mut searched_builds, mut search_fights) = (0, 0);
    for generation in 0..effort.generations {
        searched_builds += litter.iter().filter(|c| c.trials == 0.0).count();
        search_fights += litter.len() * TRIALS * 2;
        let rivals = field.rivals(TRIALS, &mut dice);
        let scores = scout.trial(&litter.iter().map(|c| &c.fighter).collect::<Vec<_>>(), &rivals, seeds::SEARCH + salt + (generation * TRIALS) as u64);
        for (mut challenger, scores) in litter.drain(..).zip(scores) {
            challenger.points += scores.iter().sum::<f32>();
            challenger.trials += TRIALS as f32;
            let niche = challenger.niche();
            if archive.get(&niche).is_none_or(|elite| elite.rate() < challenger.rate()) {
                archive.insert(niche, challenger);
            }
        }
        let mut elites = ranked(&archive);
        let parents: Vec<Fighter> = elites.iter().map(|(_, c)| c.fighter.clone()).collect();
        let favourite = |dice: &mut Dice| (dice.unit() * dice.unit() * parents.len() as f32) as usize;
        litter.extend((0..LITTER).map(|_| {
            let (mother, father) = (favourite(&mut dice), favourite(&mut dice));
            Challenger::new(child(&mut dice, &parents[mother], &parents[father]))
        }));
        for (niche, elite) in elites.drain(..).take(RETRIED) {
            archive.remove(&niche);
            litter.push(elite);
        }
    }
    litter.into_iter().filter(|c| c.trials > 0.0).for_each(|c| drop(archive.insert(c.niche(), c)));
    let finalists: Vec<Challenger> = ranked(&archive).into_iter().take(FINALISTS).map(|(_, c)| c).collect();
    let fighters: Vec<&Fighter> = finalists.iter().map(|c| &c.fighter).collect();
    let checked = field.trial(&fighters, &field.rivals(effort.validation, &mut dice), seeds::VALIDATION + salt);
    let mut order: Vec<(f32, &Challenger)> = checked.iter().map(|s| s.iter().sum::<f32>() / s.len() as f32).zip(&finalists).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let champion = order[0].1;
    let rivals = field.rivals(effort.holdout, &mut dice);
    let proof = &field.trial(&[&champion.fighter], &rivals, seeds::HOLDOUT + salt)[0];
    let holdout = Estimate::share(proof);
    let versus = (0..N).filter(|b| rivals.contains(b)).map(|b| {
        let own: Vec<f32> = rivals.iter().zip(proof).filter(|(rival, _)| **rival == b).map(|(_, score)| *score).collect();
        (BUILDS[b].name.to_string(), own.iter().sum::<f32>() / own.len() as f32)
    });
    BreakerReport {
        budget,
        searched_builds,
        niches: archive.len(),
        search_fights,
        champion: champion.recipe(holdout.value),
        holdout,
        exploitability: Estimate { value: holdout.value - 0.5, low: holdout.low - 0.5, high: holdout.high - 0.5 },
        holdout_fights: rivals.len() * 2,
        versus: versus.collect(),
        runners_up: order[1..4].iter().map(|(score, c)| c.recipe(*score)).collect(),
    }
}

fn ranked(archive: &HashMap<Niche, Challenger>) -> Vec<(Niche, Challenger)> {
    let mut elites: Vec<(Niche, Challenger)> = archive.iter().map(|(niche, c)| (*niche, c.clone())).collect();
    elites.sort_by(|a, b| b.1.rate().total_cmp(&a.1.rate()).then(a.0.cmp(&b.0)));
    elites
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_child_is_a_build_the_shop_would_sell() {
        let mut dice = Dice(4);
        let (mut mother, father) = (newborn(&mut dice, 160.0), newborn(&mut dice, 160.0));
        for _ in 0..400 {
            mother = child(&mut dice, &mother, &father);
            let (cell, spending) = fitted(&mother);
            assert!(spending.iter().sum::<f32>() <= 160.0);
            assert!((FEWEST_PARTS..=MAX_ORGANS).contains(&mother.organs.len()) && cell.organs.len() <= MAX_ORGANS);
            assert!((ROUNDEST..=LONGEST).contains(&mother.stretch));
        }
    }

    #[test]
    fn rivals_are_drawn_in_proportion_to_the_mixture() {
        let mut mixture = vec![0.0; N];
        (mixture[3], mixture[7]) = (0.75, 0.25);
        let field = Field { rules: &Rules::CALM, mixture: &mixture, budget: 110.0 };
        let rivals = field.rivals(100, &mut Dice(8));
        let count = |b| rivals.iter().filter(|r| **r == b).count();
        assert!(count(3).abs_diff(75) <= 1 && count(7).abs_diff(25) <= 1, "{rivals:?}");
    }
}
