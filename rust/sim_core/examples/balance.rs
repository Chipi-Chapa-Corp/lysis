mod lab;
use lab::*;
use sim_core::*;

#[derive(Clone, Default)]
struct Tally {
    games: f32,
    wins: f32,
    seconds: f32,
    harm: [f32; HARMS],
    cascades: u32,
    parries: u32,
}

fn duels(rules: &Rules, rounds: usize, budget: f32) {
    let run = matrix::run(rules, budget, rounds, 13);
    let games = matrix::pairs().into_iter().zip(&run.games);
    let results: Vec<([usize; 2], &Bout)> = games.flat_map(|((a, b), games)| games.iter().flat_map(move |r| [([a, b], &r.0[0]), ([b, a], &r.0[1])])).collect();
    let mut tally = vec![Tally::default(); N];
    let mut matrix = vec![[0.0_f32; N]; N];
    for (order, bout) in &results {
        for (i, points) in [(0, bout.score()), (1, 1.0 - bout.score())] {
            let t = &mut tally[order[i]];
            t.games += 1.0;
            t.wins += points;
            t.seconds += bout.seconds;
            t.cascades += bout.ledgers[i].cascades;
            t.parries += bout.ledgers[i].parries;
            t.harm.iter_mut().zip(bout.ledgers[i].dealt).for_each(|(a, b)| *a += b);
            matrix[order[i]][order[1 - i]] += points / (rounds * 2) as f32;
        }
    }
    let mut ranking: Vec<usize> = (0..N).collect();
    ranking.sort_by(|a, b| (tally[*b].wins / tally[*b].games).total_cmp(&(tally[*a].wins / tally[*a].games)));
    let decided = results.iter().filter(|(_, bout)| bout.decided()).count();
    println!("DUELS budget {budget} DNA, {} fights, {:.0}% to the death", results.len(), decided as f32 / results.len() as f32 * 100.0);
    println!("{:<14} {:>5} {:>6} {:>5} {:>5}  {}", "build", "win%", "sec", "casc", "parry", "pierce bite venom shock dart blast drain crush");
    for &b in &ranking {
        let t = &tally[b];
        let harm: Vec<String> = t.harm.iter().map(|h| format!("{:>5.0}", h / t.games)).collect();
        println!(
            "{:<14} {:>5.0} {:>6.1} {:>5.2} {:>5.2}  {}",
            BUILDS[b].name,
            t.wins / t.games * 100.0,
            t.seconds / t.games,
            t.cascades as f32 / t.games,
            t.parries as f32 / t.games,
            harm.join(" ")
        );
    }
    println!("ORGANS mean win% of the builds that carry them");
    for kind in OrganKind::ALL {
        let carriers: Vec<f32> = (0..N).filter(|&b| BUILDS[b].plan.iter().take(4).any(|(k, _)| *k == kind)).map(|b| tally[b].wins / tally[b].games * 100.0).collect();
        println!("  {:<10} {:>4.0}  in {} builds", format!("{kind:?}"), carriers.iter().sum::<f32>() / carriers.len().max(1) as f32, carriers.len());
    }
    if std::env::args().any(|a| a == "matrix") {
        for &a in &ranking {
            println!("MATRIX {:<14} {}", BUILDS[a].name, ranking.iter().map(|&b| format!("{:>4.0}", matrix[a][b] * 100.0)).collect::<String>());
        }
    }
}

fn skill(rules: &Rules, rounds: usize) {
    let results = parallel(N * rounds, |job| {
        let [quick, slow] = [1.0, 0.15].map(|skill| Fighter::new(job % N, 110.0, skill));
        (job % N, rematch(rules, job as u64 * 31 + 5, &quick, &slow).score())
    });
    println!("SKILL mirror duels, quick bot vs slow bot: {:.0}% for the quick one", results.iter().map(|r| r.1).sum::<f32>() / results.len() as f32 * 100.0);
    for (b, build) in BUILDS.iter().enumerate() {
        println!("  {:<14} {:>3.0}%", build.name, results.iter().filter(|r| r.0 == b).map(|r| r.1).sum::<f32>() / rounds as f32 * 100.0);
    }
}

fn melee(rules: &Rules, rounds: usize) {
    let crews = ffa::schedule(rounds, &mut Dice(3));
    let results = parallel(crews.len(), |job| {
        let crew = &crews[job];
        let fighters: Vec<Fighter> = crew.iter().map(|&b| Fighter::new(b, 0.0, GOOD)).collect();
        let cells = brawl(&Rules { wilds: true, ..*rules }, job as u64 * 101 + 3, &fighters, 200.0);
        let scores = crew.iter().copied().zip(cells).map(|(b, p)| (b, p.kills as f32, p.ledger.deaths as f32, p.genome.mutations));
        scores.collect::<Vec<_>>()
    });
    println!("FREE FOR ALL, {} matches of 200 s, 6 cells, growth, mutations, bosses and events on", crews.len());
    let mut sums = vec![(0.0_f32, 0.0_f32, 0.0_f32); N];
    let mut mutations = std::collections::HashMap::new();
    for (b, kills, deaths, taken) in results.into_iter().flatten() {
        sums[b] = (sums[b].0 + kills, sums[b].1 + deaths, sums[b].2 + 1.0);
        for m in taken {
            let e = mutations.entry(format!("{m:?}")).or_insert((0.0_f32, 0.0_f32));
            *e = (e.0 + kills - deaths, e.1 + 1.0);
        }
    }
    let mut order: Vec<usize> = (0..N).collect();
    let share = |b: usize| sums[b].0 / (sums[b].0 + sums[b].1).max(1.0) * 100.0;
    order.sort_by(|a, b| share(*b).total_cmp(&share(*a)));
    for b in order {
        println!("{:<14} kills/match {:>4.2} deaths/match {:>4.2} kill share {:>3.0}%", BUILDS[b].name, sums[b].0 / sums[b].2, sums[b].1 / sums[b].2, share(b));
    }
    let mut list: Vec<_> = mutations.into_iter().collect();
    list.sort_by(|a, b| (b.1.0 / b.1.1).total_cmp(&(a.1.0 / a.1.1)));
    for (name, (net, count)) in list {
        println!("  {name:<16} net kills {:>5.2}  taken {count}", net / count);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rules = if args.iter().any(|a| a == "still") { Rules::CALM } else { Rules::REAL };
    let rounds = args.get(2).and_then(|r| r.parse().ok()).unwrap_or(4);
    match args.get(1).map(String::as_str) {
        Some("skill") => skill(&rules, rounds),
        Some("melee") => melee(&rules, rounds),
        _ => duels(&rules, rounds, args.get(3).and_then(|b| b.parse().ok()).unwrap_or(110.0)),
    }
}
