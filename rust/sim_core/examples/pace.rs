use sim_core::*;
use std::time::Instant;

fn main() {
    let cells: usize = std::env::args().nth(1).and_then(|c| c.parse().ok()).unwrap_or(6);
    let mut sim = WorldSim::new(7, GameMode::Ffa);
    sim.add_player(1, false, 1);
    sim.ensure_solo_rivals(cells - 1);
    sim.players.iter_mut().for_each(|p| p.dna = 200.0);
    let mut ticks: Vec<f64> = (0..1500)
        .map(|_| {
            let clock = Instant::now();
            sim.step(1.0 / 60.0);
            sim.events.clear();
            clock.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    let mean = ticks.iter().sum::<f64>() / ticks.len() as f64;
    ticks.sort_by(f64::total_cmp);
    let mut water = FluidGrid::new(WORLD_EXTENT);
    let clock = Instant::now();
    (0..300).for_each(|k| water.step(1.0 / 60.0, k as f32));
    let fluid = clock.elapsed().as_secs_f64() * 1000.0 / 300.0;
    println!("{cells} cells: mean {mean:.3} ms, median {:.3}, p99 {:.3}, worst {:.3}; fluid alone {fluid:.3} ms", ticks[750], ticks[1485], ticks[1499]);
}
