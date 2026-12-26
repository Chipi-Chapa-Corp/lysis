use sim_core::*;
use std::f32::consts::{FRAC_PI_2, PI};

const DT: f32 = 1.0 / 60.0;

fn lone(organs: &[(OrganKind, f32)]) -> WorldSim {
    let mut sim = WorldSim::new(3, GameMode::Ffa);
    sim.add_player(1, false, 1);
    sim.pickups.clear();
    sim.primitives.iter_mut().for_each(|m| m.active = false);
    let p = &mut sim.players[0];
    p.organs = organs.iter().map(|&(k, a)| OrganSlot::new(k, 1, a)).collect();
    p.recompute_derived();
    p.regrow_body();
    sim
}

fn main() {
    let tail = OrganKind::Flagellum;
    let builds: [(&str, Vec<(OrganKind, f32)>); 7] = [
        ("no tail", vec![(OrganKind::Spike, 0.0)]),
        ("starter", vec![(OrganKind::Spike, 0.0), (tail, PI)]),
        ("two tails", vec![(OrganKind::Spike, 0.0), (tail, PI - 0.25), (tail, PI + 0.25)]),
        ("three tails", vec![(OrganKind::Spike, 0.0), (tail, PI - 0.4), (tail, PI + 0.4), (tail, PI)]),
        ("tank", vec![(OrganKind::Spike, 0.0), (tail, PI), (OrganKind::Armor, FRAC_PI_2), (OrganKind::Armor, -FRAC_PI_2)]),
        ("side plate", vec![(OrganKind::Spike, 0.0), (tail, PI), (OrganKind::Armor, FRAC_PI_2)]),
        ("jet", vec![(OrganKind::Spike, 0.0), (tail, PI), (OrganKind::Jet, PI)]),
    ];
    println!("{:<12} {:>6} {:>7} {:>7} {:>7} {:>7} {:>8} {:>7} {:>7} {:>7}", "build", "top", "t90,s", "coast,s", "turn", "stop,s", "veer/s", "wobble", "arc", "spot");
    for (name, organs) in builds {
        let mut sim = lone(&organs);
        let input = PlayerInput { move_z: -1.0, jet: name == "jet", ..Default::default() };
        sim.set_player_input(1, input);
        let mut speeds = Vec::new();
        let mut spins = Vec::new();
        let mut turned = 0.0;
        for _ in 0..150 {
            sim.step(DT);
            let p = &sim.players[0];
            speeds.push(p.vel.len());
            spins.push(p.ang_vel);
            turned += p.ang_vel * DT;
        }
        let top = speeds[100..].iter().sum::<f32>() / 50.0;
        let t90 = speeds.iter().position(|v| *v > top * 0.9).unwrap_or(0) as f32 * DT;
        let wobble = spins[100..].iter().map(|s| s.abs()).sum::<f32>() / 50.0;
        sim.set_player_input(1, PlayerInput::default());
        let mut coast = 0.0;
        while sim.players[0].vel.len() > top * 0.4 && coast < 9.0 {
            sim.step(DT);
            coast += DT;
        }
        let mut sim = lone(&organs);
        sim.set_player_input(1, PlayerInput { move_x: 1.0, move_z: -0.6, ..Default::default() });
        let mut turn = 0.0;
        for tick in 0..90 {
            sim.step(DT);
            turn += if tick >= 30 { sim.players[0].ang_vel / 60.0 } else { 0.0 };
        }
        sim.set_player_input(1, PlayerInput::default());
        let mut stop = 0.0;
        while sim.players[0].ang_vel.abs() > turn.abs() * 0.3 && stop < 9.0 {
            sim.step(DT);
            stop += DT;
        }
        sim.set_player_input(1, PlayerInput { move_x: 1.0, move_z: -1.0, ..Default::default() });
        let mut arc = 0.0;
        for tick in 0..180 {
            sim.step(DT);
            arc += if tick >= 120 { sim.players[0].vel.len() / 60.0 } else { 0.0 };
        }
        let mut sim = lone(&organs);
        sim.set_player_input(1, PlayerInput { move_x: 1.0, ..Default::default() });
        for _ in 0..60 {
            sim.step(DT);
        }
        let spot = sim.players[0].heading;
        println!("{name:<12} {top:>6.2} {t90:>7.2} {coast:>7.2} {turn:>7.2} {stop:>7.2} {:>8.2} {wobble:>7.2} {arc:>7.2} {spot:>7.2}", turned / 2.5);
    }

    let mut sim = WorldSim::new(7, GameMode::Ffa);
    sim.add_player(1, false, 1);
    sim.ensure_solo_rivals(5);
    let clock = std::time::Instant::now();
    for _ in 0..600 {
        sim.step(DT);
    }
    println!("full tick with 6 cells: {:.3} ms", clock.elapsed().as_secs_f64() * 1000.0 / 600.0);
}
