use super::report::CheeseLine;
use super::stats::Estimate;
use super::*;
use sim_core::OrganKind::*;

pub type Recipe = (&'static str, Pilot, &'static [(OrganKind, f32)]);

pub const CHEESES: [Recipe; 12] = [
    ("hold-W rush", Pilot::Rusher, &[(Spike, 0.0), (Flagellum, PI), (Flagellum, 2.7), (Flagellum, -2.7), (Spike, 0.55), (Spike, -0.55), (Armor, 1.4), (Armor, -1.4)]),
    ("armor + jaws, rush", Pilot::Rusher, &[(Mandible, 0.0), (Flagellum, PI), (Armor, 1.2), (Armor, -1.2), (Flagellum, 2.7), (Mandible, 0.5), (Mandible, -0.5)]),
    ("armor + spike, rush", Pilot::Rusher, &[(Spike, 0.0), (Flagellum, PI), (Armor, 1.2), (Armor, -1.2), (Flagellum, 2.7), (Armor, 0.45), (Spike, 0.5)]),
    ("battering ram, rush", Pilot::Rusher, &[(Armor, 0.0), (Jet, PI), (Flagellum, 2.7), (Flagellum, -2.7), (Armor, 1.2), (Armor, -1.2), (Spike, 0.5)]),
    ("spin macro", Pilot::Spinner(0.4), &[(Spike, 0.0), (Flagellum, PI), (Spike, 1.57), (Spike, -1.57), (Flagellum, 2.7), (Spike, 0.75), (Spike, -0.75)]),
    ("cocoon stall", Pilot::Staller, &[(Spike, 0.0), (Flagellum, PI), (Armor, 1.4), (Armor, -1.4), (Plastid, 2.4), (Plastid, -2.4), (Armor, 0.6)]),
    ("two bare arms, tap", Pilot::Tapper, &[(Limb, 0.5), (Flagellum, PI), (Limb, -0.5), (Flagellum, 2.7), (Plastid, 1.8), (Armor, 0.0), (Plastid, -1.8)]),
    ("stand and shoot", Pilot::Turret, &[(Needler, 0.0), (Flagellum, PI), (Needler, 0.5), (Needler, -0.5), (Ocellus, 1.2), (Plastid, -1.4), (Plastid, 1.9)]),
    ("three needlers, rush", Pilot::Rusher, &[(Needler, 0.0), (Flagellum, PI), (Needler, 0.5), (Needler, -0.5), (Ocellus, 1.2), (Plastid, -1.4), (Flagellum, 2.7)]),
    ("rear needlers, kite", Pilot::Kiter, &[(Needler, PI - 0.5), (Flagellum, PI), (Needler, PI + 0.5), (Flagellum, 2.2), (Needler, PI), (Plastid, 1.4), (Plastid, -1.4)]),
    ("spin on the spot", Pilot::Spinner(0.0), &[(Spike, 0.0), (Flagellum, PI), (Spike, 1.57), (Spike, -1.57), (Flagellum, 2.7), (Spike, 0.75), (Spike, -0.75)]),
    ("one big gun, stand", Pilot::Turret, &[(Needler, 0.0), (Flagellum, PI), (Plastid, 1.2)]),
];

pub fn cook((_, pilot, organs): &Recipe, budget: f32) -> Fighter {
    Fighter { pilot: *pilot, organs: organs.to_vec(), ..Fighter::new(0, budget, 1.0) }
}

pub fn battery(rules: &Rules, recipes: &[Recipe], tiers: &[f32], rounds: usize) -> Vec<CheeseLine> {
    let panel = N * rounds;
    let scores = parallel(recipes.len() * tiers.len() * panel, |job| {
        let (recipe, budget) = (&recipes[job / panel / tiers.len()], tiers[job / panel % tiers.len()]);
        let meal = rematch(rules, seeds::CHEESE + (job % panel) as u64, &cook(recipe, budget), &Fighter::new(job % N, budget, GOOD));
        (meal.score(), meal.0.iter().filter(|bout| !bout.decided()).count() as f32 * 0.5)
    });
    let blocks: Vec<&[(f32, f32)]> = scores.chunks(panel).collect();
    let lines = recipes.iter().zip(blocks.chunks(tiers.len()));
    lines
        .map(|(recipe, blocks)| CheeseLine {
            name: recipe.0.to_string(),
            score: blocks.iter().map(|block| Estimate::share(&block.iter().map(|s| s.0).collect::<Vec<_>>())).collect(),
            timeouts: blocks.iter().map(|block| block.iter().map(|s| s.1).sum::<f32>() / panel as f32).collect(),
        })
        .collect()
}
