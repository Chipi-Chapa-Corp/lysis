use sim_core::*;

fn main() {
    println!(
        "{:>5} {:>7} {:>7} {:>8} {:>8} {:>7} {:>8} {:>7} {:>9} {:>8}",
        "seed", "deaths", "pierce", "clang", "engulf", "bites", "rupture", "organs", "maxspeed", "idle hp"
    );
    for seed in 1..=6 {
        let mut sim = WorldSim::new(seed, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(3);
        let mut tally = [0u32; EVENT_COUNT];
        let mut fastest = 0.0_f32;
        let mut hp_after_minute = 0.0;
        for tick in 0..60 * 180 {
            sim.step(1.0 / 60.0);
            for e in sim.drain_events() {
                tally[e.kind as usize] += 1;
            }
            for p in &sim.players {
                assert!(p.pos.len().is_finite() && p.body.area().is_finite(), "seed {seed} tick {tick}: body blew up");
                fastest = fastest.max(p.vel.len());
            }
            if tick == 3600 {
                hp_after_minute = sim.players[0].hp / sim.players[0].max_hp;
            }
        }
        let organs: usize = sim.players.iter().map(|p| p.organs.len()).sum();
        println!(
            "{seed:>5} {:>7} {:>7} {:>8} {:>8} {:>7} {:>8} {organs:>7} {fastest:>9.1} {hp_after_minute:>8.2}",
            tally[EVENT_CELL_DEATH as usize],
            tally[EVENT_PIERCE as usize],
            tally[EVENT_BLOCK_CLANG as usize],
            tally[EVENT_ENGULF as usize],
            tally[EVENT_BITE as usize],
            tally[EVENT_RUPTURE as usize]
        );
    }
}
