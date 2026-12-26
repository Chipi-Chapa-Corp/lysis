mod lab;
use lab::*;
use sim_core::*;

const USAGE: &str = "train genes.txt <generations> <spread> <seed>, continues from genes.txt when it exists";
const LITTER: usize = 10;
const ELITE: usize = 3;
const CROSSBRED: usize = 1;
const ROSTER_TRIALS: usize = 5;
const CHEESE_TRIALS: usize = 3;
const TRIALS: usize = ROSTER_TRIALS + CHEESE_TRIALS;
const TIERS: [f32; 4] = [40.0, 80.0, 110.0, 160.0];
const FOCUS: [usize; 4] = [0, 4, 11, 1];
const SETTLED_SPREAD: f32 = 6.0;
const PACE: f32 = 0.6;
const RULES: Rules = Rules { stalemate: Some(25.0), cap: 60.0, ..Rules::CALM };
const DRAW: f32 = 0.15;
const DRAW_EDGE: f32 = 0.25;

type Mean = [f32; TRAITS];

fn save(path: &str, means: &[Mean]) {
    let lines = means.iter().map(|mean| mean.map(|g| format!("{g:.0}")).join(", ") + "\n");
    std::fs::write(path, lines.collect::<String>()).unwrap();
}

fn load(path: &str) -> Option<Vec<Mean>> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.lines().map(|line| line.split(", ").map(|g| g.parse().unwrap()).collect::<Vec<f32>>().try_into().unwrap()).collect())
}

fn worth(bout: &Bout, seat: usize) -> f32 {
    if bout.decided() { bout.score_of(seat) } else { DRAW + DRAW_EDGE * (bout.left[seat] - bout.left[1 - seat]) }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path, generations, wide, seed] = args.as_slice() else { panic!("{USAGE}") };
    let (generations, wide): (usize, f32) = (generations.parse().unwrap(), wide.parse().unwrap());
    let mut dice = Dice(seed.parse().unwrap());
    let mut means = load(path).unwrap_or_else(|| BUILDS.iter().map(|b| b.genes.map(f32::from)).collect());
    for generation in 0..generations {
        let spread = wide + (SETTLED_SPREAD - wide) * generation as f32 / generations as f32;
        let round = |mean: &Mean| mean.map(|g| g.round() as u8);
        let mut child = |mean: &Mean, k: usize| match k {
            0 => round(mean),
            CROSSBRED => {
                let mate = means[dice.below(N)];
                round(&core::array::from_fn(|g| if dice.unit() < 0.5 { mean[g] } else { mate[g] }))
            }
            _ => round(&mean.map(|g| (g + dice.bell() * spread).clamp(0.0, 100.0))),
        };
        let litters: Vec<Vec<Genes>> = means.iter().map(|mean| (0..LITTER).map(|k| child(mean, k)).collect()).collect();
        let rivals: Vec<Fighter> = (0..N * TRIALS)
            .map(|k| {
                let (trial, budget) = (k % TRIALS, TIERS[(k / TRIALS + k + generation) % TIERS.len()]);
                match trial.checked_sub(ROSTER_TRIALS) {
                    Some(0) => cook(&CHEESES[dice.below(CHEESES.len())], budget),
                    Some(_) => cook(&CHEESES[FOCUS[dice.below(FOCUS.len())]], budget),
                    None => {
                        let build = dice.below(N);
                        Fighter { genes: round(&means[build]), ..Fighter::new(build, budget, GOOD) }
                    }
                }
            })
            .collect();
        let salt = dice.0;
        let results = parallel(N * LITTER * TRIALS, |job| {
            let (build, k, trial) = (job / TRIALS / LITTER, job / TRIALS % LITTER, job % TRIALS);
            let rival = &rivals[build * TRIALS + trial];
            let own = Fighter { genes: litters[build][k], ..Fighter::new(build, rival.budget, GOOD) };
            let games = rematch(&RULES, salt.wrapping_add((build * TRIALS + trial) as u64), &own, rival);
            ((worth(&games.0[0], 0) + worth(&games.0[1], 1)) * 0.5, games.score(), games.0.iter().filter(|b| b.decided()).count())
        });
        for (build, mean) in means.iter_mut().enumerate() {
            let score = |k: usize| results[(build * LITTER + k) * TRIALS..][..TRIALS].iter().map(|r| r.0).sum::<f32>();
            let mut order: Vec<usize> = (0..LITTER).collect();
            order.sort_by(|a, b| score(*b).total_cmp(&score(*a)));
            for (g, value) in mean.iter_mut().enumerate() {
                let best = order[..ELITE].iter().map(|&k| litters[build][k][g] as f32).sum::<f32>() / ELITE as f32;
                *value += (best - *value) * PACE;
            }
        }
        save(path, &means);
        let parents = |wanted: &dyn Fn(usize) -> bool| {
            let scores: Vec<f32> = (0..results.len()).filter(|job| job / TRIALS % LITTER == 0 && wanted(job % TRIALS)).map(|job| results[job].1).collect();
            scores.iter().sum::<f32>() / scores.len() as f32 * 100.0
        };
        let decided = results.iter().map(|r| r.2).sum::<usize>() as f32 / results.len() as f32 * 50.0;
        println!("generation {generation} spread {spread:.0} decided {decided:.0}% | against roster {:.0}%, against cheese {:.0}%", parents(&|t| t < ROSTER_TRIALS), parents(&|t| t >= ROSTER_TRIALS));
    }
}
