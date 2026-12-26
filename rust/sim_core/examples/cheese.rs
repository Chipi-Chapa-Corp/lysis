mod lab;
use lab::*;
use sim_core::*;

fn main() {
    let wanted = std::env::args().nth(1).unwrap();
    let args: Vec<f32> = std::env::args().skip(2).map(|a| a.parse().unwrap()).collect();
    let (rounds, matches, budgets) = (args[0] as usize, args[1] as usize, &args[2..]);
    println!("mindless pilots against the whole roster: duel win% at {budgets:?} DNA, then kill share in a six-cell brawl");
    for recipe in CHEESES.iter().filter(|recipe| wanted.split(',').any(|part| recipe.0.contains(part))) {
        let duels: Vec<String> = cheese::battery(&Rules::CALM, &[*recipe], budgets, rounds)[0].score.iter().map(|s| format!("{:>4.0}", s.value * 100.0)).collect();
        let brawls = parallel(matches, |job| {
            let crew: Vec<Fighter> = std::iter::once(cook(recipe, 0.0)).chain(ffa::schedule(1, &mut Dice(job as u64))[0][1..].iter().map(|&b| Fighter::new(b, 0.0, GOOD))).collect();
            let cell = &brawl(&Rules::CALM_WITH_FOOD, job as u64 * 101 + 9, &crew, 200.0)[0];
            (cell.kills as f32, cell.ledger.deaths as f32, cell.ledger.dealt)
        });
        let (kills, deaths) = brawls.iter().fold((0.0, 0.0), |sum, b| (sum.0 + b.0, sum.1 + b.1));
        let harm: Vec<String> = (0..HARMS).map(|h| format!("{:.0}", brawls.iter().map(|b| b.2[h]).sum::<f32>() / brawls.len() as f32)).collect();
        println!("{:<26} {}   brawl {:>3.0}%  ({:.1} kills, {:.1} deaths)  pierce/bite/venom/shock/dart/blast/drain/crush {}", recipe.0, duels.join(" "), kills / (kills + deaths).max(1.0) * 100.0, kills / brawls.len() as f32, deaths / brawls.len() as f32, harm.join(" "));
    }
}
