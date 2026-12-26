use crate::combat::Harm;
use crate::hit::{Blow, Origin, Verdict};
use crate::*;
use core::f32::consts::{FRAC_PI_2, PI};
use OrganKind::*;

const DT: f32 = 1.0 / 60.0;

type Crew<'a> = &'a [(Vec2, f32, &'a [(OrganKind, f32)])];

fn pool(crew: Crew) -> WorldSim {
    let mut sim = WorldSim::new(11, GameMode::Ffa);
    sim.boss_timer = f32::MAX;
    sim.happening_timer = f32::MAX;
    sim.obstacles.clear();
    sim.pickups.clear();
    sim.primitives.iter_mut().for_each(|m| m.active = false);
    for (i, &(at, heading, organs)) in crew.iter().enumerate() {
        sim.add_player(i as i32 + 1, false, i as u8);
        let p = &mut sim.players[i];
        p.organs = organs.iter().map(|&(kind, angle)| OrganSlot::new(kind, 1, angle)).collect();
        (p.pos, p.heading, p.depth, p.y) = (at, heading, DepthLayer::Pelagic, DepthLayer::Pelagic.y_height());
        p.genome.offer_timer = f32::MAX;
        p.recompute_derived();
        p.regrow_body();
        p.hp = p.max_hp;
        p.energy = p.max_energy;
        p.grace = 0.0;
    }
    sim
}

fn run(sim: &mut WorldSim, seconds: f32) -> Vec<SimEvent> {
    let mut seen = Vec::new();
    for _ in 0..(seconds / DT) as usize {
        sim.step(DT);
        seen.append(&mut sim.events);
    }
    seen
}

fn saw(events: &[SimEvent], kind: u8) -> bool {
    events.iter().any(|e| e.kind == kind)
}

#[test]
fn a_siphon_dash_goes_wherever_the_nozzle_is_not() {
    for mount in [PI, FRAC_PI_2, -FRAC_PI_2, 0.0] {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Jet, mount)])]);
        sim.set_player_input(1, PlayerInput { jet: true, ..Default::default() });
        let events = run(&mut sim, 0.1);
        assert!(saw(&events, EVENT_DASH));
        let away = Vec2::from_angle(mount) * -1.0;
        assert!(sim.players[0].vel.dot(away) > 4.0, "nozzle at {mount} gave {:?}", sim.players[0].vel);
    }
}

#[test]
fn venom_and_a_coil_make_a_storm_only_together() {
    let raid = |organs: &[(OrganKind, f32)]| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, organs), (Vec2::new(5.4, 0.0), 0.0, &[(Spike, 0.0)])]);
        sim.set_player_input(1, PlayerInput { toxin_bomb: true, aim_x: 1.0, ..Default::default() });
        run(&mut sim, 1.4);
        let cloud = sim.bombs.iter().fold(Vec2::ZERO, |sum, b| sum + b.pos * (1.0 / sim.bombs.len() as f32));
        for (i, at) in [cloud, cloud + Vec2::new(4.6, 0.0)].into_iter().enumerate() {
            sim.players[i].pos = at;
            sim.players[i].regrow_body();
        }
        let before = sim.players[1].hp;
        sim.set_player_input(1, PlayerInput { shock: true, ..Default::default() });
        let events = run(&mut sim, 0.1);
        (saw(&events, EVENT_STORM), before - sim.players[1].hp, sim.bombs.len())
    };
    let (storm, hurt, left) = raid(&[(Toxin, 1.6), (Shock, -1.6)]);
    let (_, _, cloud) = raid(&[(Toxin, 1.6)]);
    assert!(storm && hurt > 6.0, "storm {storm} hurt {hurt}");
    assert!(left < cloud, "the storm must burn the cloud it feeds on: {left} of {cloud} puffs left");
    let (calm, _, _) = raid(&[(Shock, -1.6)]);
    assert!(!calm);
}

#[test]
fn a_coil_beside_a_plate_guards_instead_of_shooting() {
    let swimmer: &[(OrganKind, f32)] = &[(Flagellum, PI)];
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Armor, 0.0), (Shock, 0.5)]), (Vec2::new(3.4, 0.0), PI, swimmer)]);
    sim.set_player_input(1, PlayerInput { shock: true, ..Default::default() });
    run(&mut sim, 0.05);
    assert!(sim.arcs.is_empty(), "a grounded coil must not discharge on click");
    sim.set_player_input(1, PlayerInput::default());
    sim.set_player_input(2, PlayerInput { move_z: -1.0, ..Default::default() });
    let before = sim.players[1].hp;
    run(&mut sim, 1.0);
    assert!(sim.players[1].hp < before - 4.0, "touching a live shell must hurt: {before} -> {}", sim.players[1].hp);
}

#[test]
fn a_live_shell_burns_harder_at_speed() {
    let burn = |speed: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Armor, 0.0), (Shock, 0.5)]), (Vec2::new(4.6, 0.0), PI, &[(Plastid, PI)])]);
        let (shell, prey) = (sim.players[0].body.mass, sim.players[1].body.mass);
        sim.players[0].shove(Vec2::new(speed * shell, 0.0));
        sim.players[1].shove(Vec2::new((speed - 6.0) * prey, 0.0));
        for _ in 0..60 {
            sim.step(DT);
            if sim.players[1].hp < sim.players[1].max_hp {
                break;
            }
        }
        sim.players[1].max_hp - sim.players[1].hp
    };
    let (parked, charging) = (burn(0.0), burn(8.0));
    assert!(parked > 3.0 && charging > parked * 1.4, "parked {parked}, charging {charging}");
}

#[test]
fn a_well_timed_parry_turns_the_ram_around() {
    let duel = |parry: bool, fan: f32| {
        let lancer: &[(OrganKind, f32)] = &[(Spike, 0.0), (Flagellum, PI)];
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Reflexor, fan)]), (Vec2::new(6.0, 0.0), PI, lancer)]);
        sim.set_player_input(2, PlayerInput { move_z: -1.0, ..Default::default() });
        let mut events = Vec::new();
        for _ in 0..90 {
            let near = (sim.players[1].pos - sim.players[0].pos).len() < 4.4;
            sim.set_player_input(1, PlayerInput { parry: parry && near, ..Default::default() });
            sim.step(DT);
            events.append(&mut sim.events);
        }
        let lost = |i: usize| sim.players[i].max_hp - sim.players[i].hp;
        (saw(&events, EVENT_PARRY), lost(0), lost(1))
    };
    let (caught, lost, dealt) = duel(true, 0.7);
    let (_, open_wound, _) = duel(false, 0.7);
    assert!(!duel(true, 2.6).0, "a fan turned away must not catch what comes from the front");
    assert!(open_wound > 4.0, "the ram itself must land when nobody parries: {open_wound}");
    assert!(caught && lost < open_wound * 0.6 && dealt > 5.0, "caught {caught} lost {lost} of {open_wound} dealt {dealt}");
}

#[test]
fn a_raised_fan_stops_even_a_creeping_blade() {
    let creep = |parry: bool| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Reflexor, 0.0)]), (Vec2::new(5.2, 0.0), PI, &[(Spike, 0.0), (Flagellum, PI)])]);
        sim.set_player_input(2, PlayerInput { move_z: -1.0, ..Default::default() });
        let (mut closest, mut caught) = (f32::MAX, false);
        for _ in 0..60 {
            sim.set_player_input(1, PlayerInput { parry, ..Default::default() });
            sim.step(DT);
            caught |= saw(&sim.events, EVENT_PARRY);
            let foe = &sim.players[1].body;
            closest = closest.min(sim.players[0].body.nearest_surface(crate::body::span(foe, &foe.rods[0]).1).distance);
        }
        (closest, caught)
    };
    let ((stabbed, _), (stopped, caught)) = (creep(false), creep(true));
    assert!(caught && stopped > stabbed + 0.2, "stopped at {stopped}, unguarded {stabbed}");
}

#[test]
fn every_geyser_warns_where_it_will_strike() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)])]);
    sim.unleash(HappeningKind::Upheaval);
    let events = run(&mut sim, 12.0);
    let spots = |kind: u8| events.iter().filter(|e| e.kind == kind).map(|e| (e.x, e.z)).collect::<Vec<_>>();
    let (warned, struck) = (spots(EVENT_RUMBLE), spots(EVENT_ERUPT));
    assert!(struck.len() > 6);
    assert_eq!(warned, struck);
}

#[test]
fn a_synergy_names_the_two_organs_it_ties_together() {
    let organs = [(Ocellus, 1.0), (Flagellum, PI), (Needler, -1.0), (Needler, 0.4)].map(|(kind, at)| OrganSlot::new(kind, 1, at));
    assert_eq!(Synergy::HunterEye.link(&organs), Some((0, 3)));
    assert_eq!(Synergy::Railgun.link(&organs), None);
}

#[test]
fn healthy_prey_is_only_nibbled_unless_bitten_from_behind_or_stunned() {
    let bite = |facing: f32, stun: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Mandible, 0.0)]), (Vec2::new(4.6, 0.0), facing, &[(Flagellum, PI)])]);
        (sim.players[1].stun, sim.players[1].organs[0].angle_offset) = (stun, 1.5);
        let before = sim.players[1].hp;
        let biter = &mut sim.players[0];
        biter.shove(Vec2::new(9.0 * biter.body.mass, 0.0));
        run(&mut sim, 0.4);
        before - sim.players[1].hp
    };
    let (nibble, nape, helpless) = (bite(PI, 0.0), bite(0.0, 0.0), bite(PI, 1.0));
    assert!(nibble > 0.0 && nape > nibble * 1.8 && helpless > nibble * 2.0, "nibble {nibble} nape {nape} helpless {helpless}");
}

#[test]
fn more_barrels_shoot_faster_but_never_in_proportion_and_cost_energy_each_time() {
    let shoot = |guns: &[(OrganKind, f32)]| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, guns)]);
        sim.set_player_input(1, PlayerInput { shock: true, aim_x: 9.0, ..Default::default() });
        let shots = run(&mut sim, 4.0).iter().filter(|e| e.kind == EVENT_DART).count() as f32;
        (shots, sim.players[0].energy)
    };
    let (one, rested) = shoot(&[(Needler, 0.0)]);
    let (three, tired) = shoot(&[(Needler, 0.0), (Needler, 0.6), (Needler, -0.6)]);
    assert!(three > one * 1.2 && three < one * 2.0, "one barrel {one}, three {three}");
    assert!(tired < rested);
}

#[test]
fn plates_bounce_needles_and_only_charged_ones_pierce() {
    let volley = |gun: &[(OrganKind, f32)], hide: &[(OrganKind, f32)]| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, gun), (Vec2::new(6.5, 0.0), PI, hide)]);
        sim.set_player_input(1, PlayerInput { shock: true, aim_x: 6.5, ..Default::default() });
        let before = sim.players[1].hp;
        let events = run(&mut sim, 0.6);
        (before - sim.players[1].hp, saw(&events, EVENT_DEFLECT))
    };
    let gun = [(Needler, 0.0)];
    let (bare, _) = volley(&gun, &[(Flagellum, PI)]);
    let (hurt, bounced) = volley(&gun, &[(Armor, 0.0)]);
    let (pierced, _) = volley(&[(Needler, 0.0), (Shock, 0.8)], &[(Armor, 0.0)]);
    assert!(bounced && hurt < bare * 0.4, "bare {bare} plated {hurt}");
    assert!(pierced > hurt * 2.0, "charged {pierced} plain {hurt}");
}

#[test]
fn a_limb_reaches_for_the_cursor_and_carries_the_organ_on_its_root() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Limb, 0.5), (Spike, 0.5), (Spike, -1.5)])]);
    let mut tip_at = |x: f32, z: f32| {
        sim.set_player_input(1, PlayerInput { aim_x: x, aim_z: z, ..Default::default() });
        run(&mut sim, 0.7);
        let p = &sim.players[0];
        assert!(p.on_limb(1) && !p.on_limb(2));
        p.socket(1).at - p.pos
    };
    let (side, ahead) = (tip_at(1.0, 8.0), tip_at(8.0, -1.0));
    assert!((side - ahead).len() > 1.5, "the hand must follow the cursor: {side:?} {ahead:?}");
    assert!(ahead.len() > 2.5, "an arm must reach past the membrane: {ahead:?}");
}

#[test]
fn an_arm_whips_after_the_cursor_mid_strike_and_feints_when_let_go_early() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Limb, 0.0), (Spike, 0.0)])]);
    let look = |sim: &mut WorldSim, side: f32, shock: bool| {
        let to = sim.players[0].pos + Vec2::from_angle(side) * 6.0;
        sim.set_player_input(1, PlayerInput { aim_x: to.x, aim_z: to.y, shock, ..Default::default() });
    };
    look(&mut sim, 1.2, false);
    run(&mut sim, 1.0);
    let raised = sim.players[0].limbs[0].aim;
    look(&mut sim, -1.2, false);
    run(&mut sim, 0.15);
    let turning = sim.players[0].limbs[0].aim;
    assert!(raised > 1.0 && turning > 0.0 && turning < raised, "raised {raised}, turning {turning}");
    run(&mut sim, 2.0);
    assert!(sim.players[0].limbs[0].aim < -1.0);
    look(&mut sim, -1.2, true);
    while !sim.players[0].limbs[0].thrusting() {
        sim.step(DT);
    }
    let struck = sim.players[0].limbs[0];
    look(&mut sim, 1.2, true);
    let mut aim = struck.aim;
    for _ in 0..6 {
        sim.step(DT);
        let swept = sim.players[0].limbs[0].aim - aim;
        assert!(swept > 0.0 && swept < 0.1, "a strike must sweep smoothly, not by {swept}");
        aim += swept;
    }
    let whipped = sim.players[0].limbs[0];
    assert!(whipped.thrusting() && whipped.wind > struck.wind + 0.1, "wind {} -> {}", struck.wind, whipped.wind);

    look(&mut sim, 1.2, false);
    run(&mut sim, 2.0);
    look(&mut sim, 1.2, true);
    run(&mut sim, 0.1);
    let (spent, winding) = (sim.players[0].energy, sim.players[0].limbs[0]);
    assert!(winding.punch > 0.0 && !winding.thrusting());
    look(&mut sim, 1.2, false);
    sim.step(DT);
    assert!(sim.players[0].energy > spent + 4.0, "a feint must refund: {spent} -> {}", sim.players[0].energy);
    for _ in 0..30 {
        assert_eq!(sim.players[0].limbs[0].punch, 0.0, "a feint must never strike");
        sim.step(DT);
    }
}

#[test]
fn a_torn_organ_feeds_but_never_grafts() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0), (Flagellum, PI)])]);
    let dna = sim.players[0].dna;
    sim.spawn_pickup(PickupKind::TornOrgan, Shock, Vec2::new(2.2, 0.0), DepthLayer::Pelagic.y_height(), Vec2::ZERO, 7.0);
    sim.set_player_input(1, PlayerInput { move_z: -0.4, ..Default::default() });
    run(&mut sim, 5.0);
    assert!(sim.players[0].dna > dna + 3.0, "{dna} -> {}", sim.players[0].dna);
    assert_eq!(sim.players[0].organs.len(), 2);
}

#[test]
fn rocks_stop_you_and_shells_can_be_pushed() {
    let depth = DepthLayer::Pelagic.y_height();
    let swim = |obstacle: Obstacle| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Flagellum, PI), (Flagellum, 2.7)])]);
        let start = obstacle.pos;
        sim.obstacles.push(obstacle);
        sim.set_player_input(1, PlayerInput { move_z: -1.0, ..Default::default() });
        for _ in 0..180 {
            sim.step(DT);
            let gap = (sim.players[0].pos - sim.obstacles[0].pos).len() - sim.obstacles[0].radius;
            assert!(gap > 0.2, "a cell went into the obstacle: {gap}");
        }
        (sim.obstacles[0].pos - start).len()
    };
    let rock = swim(Obstacle::new(ObstacleKind::Grain, Vec2::new(8.0, 0.0), depth, 3.0, 0.3));
    let shell = swim(Obstacle::new(ObstacleKind::Frustule, Vec2::new(5.0, 0.0), depth, 1.2, 0.3));
    assert!(rock < 1.0 && shell > 2.0, "rock moved {rock}, shell moved {shell}");
}

#[test]
fn even_a_monster_needs_several_strikes_to_kill() {
    for weapon in [Spike, Mandible] {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(weapon, 0.0)]), (Vec2::new(5.0, 0.0), 0.0, &[(Flagellum, PI)])]);
        sim.players[0].organs[0].level = MAX_ORGAN_LEVEL;
        sim.players[0].recompute_derived();
        sim.players[0].regrow_body();
        sim.players[0].vel = Vec2::new(22.0, 0.0);
        run(&mut sim, 0.35);
        let share = 1.0 - sim.players[1].hp / sim.players[1].max_hp;
        assert!((0.12..0.40).contains(&share), "one strike of a grown {weapon:?} took {share}");
    }
}

#[test]
fn a_dead_cell_leaves_its_wounds_behind() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)])]);
    let p = &mut sim.players[0];
    (p.bleeding, p.venom, p.stun, p.surge, p.inhale) = (20.0, 3.0, 1.0, 1.0, 1.0);
    p.exposure = [4.0; HARMS];
    p.respawn(Vec2::ZERO);
    run(&mut sim, 2.0);
    assert!(sim.players[0].hp >= sim.players[0].max_hp, "a newborn is bleeding from a past life");
}

#[test]
fn three_kinds_of_harm_burst_into_a_cascade_once() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)]), (Vec2::new(9.0, 0.0), 0.0, &[(Spike, 0.0)])]);
    let mut cascades = |kinds: &[Harm]| {
        for &kind in kinds {
            sim.harm(1, 0, 1.0, kind);
        }
        sim.events.drain(..).filter(|e| e.kind == EVENT_CASCADE).count()
    };
    assert_eq!(cascades(&[Harm::Venom, Harm::Venom, Harm::Shock, Harm::Shock]), 0);
    assert_eq!(cascades(&[Harm::Dart, Harm::Pierce, Harm::Blast]), 1);
}

#[test]
fn blades_dull_while_jaws_and_arms_mature() {
    let aged = |kind: OrganKind| {
        let mut organ = OrganSlot::new(kind, 1, 0.0);
        let fresh = organ.potency();
        organ.used = 1.0;
        organ.potency() / fresh
    };
    assert!(aged(Spike) < 0.8 && aged(Needler) < 0.9 && aged(Armor) < 0.95);
    assert!(aged(Mandible) > 1.3 && aged(Limb) > 1.3);
}

#[test]
fn a_mutation_makes_its_organ_cheap_and_the_oldest_one_fades() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)])]);
    let full = sim.players[0].price(Shock, 1.0);
    for mutation in [Mutation::Leech, Mutation::Berserk, Mutation::Gigantism, Mutation::ChainLightning] {
        sim.players[0].genome.offer = Some(mutation);
        sim.set_player_input(1, PlayerInput::default());
        run(&mut sim, 0.05);
        sim.set_player_input(1, PlayerInput { absorb: true, ..Default::default() });
        run(&mut sim, 0.05);
    }
    let p = &sim.players[0];
    assert!(p.price(Shock, 1.0) <= full * 0.55);
    assert!(!p.mutated(Mutation::Leech) && p.mutated(Mutation::ChainLightning), "{:?}", p.genome.mutations);
}

#[test]
fn the_matriarch_splits_and_other_bosses_leave_a_mutation() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)])]);
    let slay = |sim: &mut WorldSim, kind: BossKind| {
        let peer = sim.summon(kind, Vec2::new(14.0, 0.0), DepthLayer::Pelagic);
        let boss = sim.players.iter_mut().find(|p| p.peer_id == peer).unwrap();
        boss.last_attacker_peer = 1;
        boss.hp = 0.0;
        run(sim, 0.1);
    };
    slay(&mut sim, BossKind::Matriarch);
    assert_eq!(sim.players.iter().filter(|p| p.boss == Some(BossKind::Daughter)).count(), 2);
    slay(&mut sim, BossKind::Maw);
    assert!(sim.players[0].genome.offer.is_some());
}

#[test]
fn a_joining_client_sees_the_whole_world() {
    let mut host = WorldSim::new(5, GameMode::Ffa);
    host.add_player(1, false, 1);
    let p = &mut host.players[0];
    p.organs.push(OrganSlot::new(Limb, 2, 0.6));
    p.organs[0].used = 0.5;
    p.genome.offer = Some(Mutation::Volley);
    p.genome.offer_timer = 20.0;
    p.genome.mutations.push(Mutation::Leech);
    p.recompute_derived();
    host.summon(BossKind::Dynamo, Vec2::new(20.0, 0.0), DepthLayer::Pelagic);
    run(&mut host, 0.5);
    let mut client = WorldSim::new(99, GameMode::Ffa);
    assert!(client.apply_network_snapshot(&host.encode_network_snapshot()));
    assert_eq!(client.obstacles.len(), host.obstacles.len());
    let (a, b) = (&host.players[0], &client.players[0]);
    assert_eq!((a.limbs.len(), a.genome.offer, &a.genome.mutations), (b.limbs.len(), b.genome.offer, &b.genome.mutations));
    assert!(a.organs.iter().zip(&b.organs).all(|(x, y)| (x.used - y.used).abs() < 0.02));
    assert!((a.socket(2).at - b.socket(2).at).len() < 0.05);
    assert!(client.players.iter().any(|p| p.boss == Some(BossKind::Dynamo)));
}

#[test]
fn every_happening_and_a_crowd_of_bots_stay_finite() {
    let mut sim = WorldSim::new(404, GameMode::Ffa);
    for peer in 1..=6 {
        sim.add_player(-peer, true, peer as u8);
    }
    for kind in HappeningKind::ALL {
        sim.unleash(kind);
        run(&mut sim, 20.0);
        for p in &sim.players {
            let sane = p.pos.x.is_finite() && p.pos.len() < 90.0 && p.hp.is_finite() && p.vel.len() < 80.0;
            assert!(sane, "{kind:?} broke cell {}: {:?} {:?}", p.peer_id, p.pos, p.vel);
        }
    }
}

#[test]
fn any_tail_can_lunge_but_barely_steers_meanwhile() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Flagellum, PI)]), (Vec2::new(0.0, 12.0), 0.0, &[(Spike, 0.0)])]);
    for peer in [1, 2] {
        sim.set_player_input(peer, PlayerInput { jet: true, ..Default::default() });
    }
    run(&mut sim, 0.7);
    assert!(sim.players[0].vel.x > 4.0, "a lunge must be felt: {:?}", sim.players[0].vel);
    assert!(sim.players[1].vel.len() < 1.0, "no tail, no lunge: {:?}", sim.players[1].vel);
    let turned = |lunge: bool| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Flagellum, PI)])]);
        sim.set_player_input(1, PlayerInput { jet: lunge, move_x: 1.0, ..Default::default() });
        run(&mut sim, 0.33);
        sim.players[0].heading.abs()
    };
    assert!(turned(true) < turned(false) * 0.6, "{} against {}", turned(true), turned(false));
}

#[test]
fn a_charge_from_behind_cuts_deeper_and_throws_the_two_apart() {
    let charge = |heading: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)]), (Vec2::new(5.0, 0.0), heading, &[(Plastid, FRAC_PI_2)])]);
        sim.players[0].vel = Vec2::new(12.0, 0.0);
        let mut apart = 0.0_f32;
        for _ in 0..40 {
            sim.step(DT);
            apart = apart.max((sim.players[1].vel - sim.players[0].vel).x);
        }
        (sim.players[1].max_hp - sim.players[1].hp, apart)
    };
    let ((back, apart), (face, _)) = (charge(0.0), charge(PI));
    assert!(back > face * 1.25 && face > 5.0, "back {back} face {face}");
    assert!(apart > 5.0, "a landed charge must throw them apart: {apart}");
}

const WHEEL: &[(OrganKind, f32)] = &[(Spike, 0.0), (Spike, 0.75), (Spike, -0.75), (Spike, 1.57), (Spike, -1.57), (Flagellum, PI)];

#[test]
fn spinning_on_the_spot_scratches_while_a_charge_wounds() {
    let hurt = |turned: f32, gap: f32, speed: f32, steer: f32| {
        let mut sim = pool(&[(Vec2::ZERO, turned, WHEEL), (Vec2::new(gap, 0.0), FRAC_PI_2, &[(Plastid, PI)])]);
        sim.players[0].vel = Vec2::new(speed, 0.0);
        sim.set_player_input(1, PlayerInput { move_x: steer, ..Default::default() });
        run(&mut sim, 0.6);
        sim.players[1].max_hp - sim.players[1].hp
    };
    let charged = hurt(0.0, 4.0, 12.0, 0.0);
    let spun = (0..12).map(|start| hurt(start as f32 * 0.5, 3.6, 0.0, 1.0)).sum::<f32>() / 12.0;
    assert!(charged > 12.0 && spun < charged * 0.2, "spinning {spun}, charging {charged}");
}

#[test]
fn a_planted_gunner_shoots_as_hard_as_a_swimming_one_and_a_bigger_gun_tires_faster() {
    let shot = |stroke: f32, level: u8| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Needler, 0.0)])]);
        sim.players[0].organs[0].level = level;
        sim.set_player_input(1, PlayerInput { shock: true, move_z: -stroke, aim_x: 9.0, ..Default::default() });
        let rested = sim.players[0].energy;
        sim.players[0].dart_cooldown = 0.0;
        sim.try_darts(0);
        (sim.darts[0].damage, rested - sim.players[0].energy)
    };
    let volleys = [-1.0, 0.0, 0.5, 1.0].map(|stroke| shot(stroke, 1).0);
    assert!(volleys.iter().all(|punch| *punch == volleys[0]), "{volleys:?}");
    assert!(shot(1.0, 2).0 > shot(1.0, 1).0 && shot(1.0, 2).1 > shot(1.0, 1).1);
}

#[test]
fn a_resting_tail_never_sculls_however_the_helm_is_worked() {
    let swim = |throttle: f32, tails: &[(OrganKind, f32)], helm: &dyn Fn(usize) -> f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, tails)]);
        sim.fluid.calm_water = true;
        let mut travelled = 0.0;
        for tick in 0..240 {
            sim.set_player_input(1, PlayerInput { move_z: -throttle, move_x: helm(tick), ..Default::default() });
            sim.step(DT);
            travelled += if tick >= 120 { sim.players[0].vel.len() / 120.0 } else { 0.0 };
        }
        travelled
    };
    for tails in [&[(Flagellum, PI)][..], &[(Flagellum, PI), (Flagellum, 2.7)][..]] {
        let top = swim(1.0, tails, &|_| 0.0);
        for beat in [1, 3, 6, 12, 30] {
            for (left, right) in [(1.0, 1.0), (1.0, 0.0), (1.0, -1.0)] {
                let free = swim(0.0, tails, &|tick| if tick / beat % 2 == 0 { left } else { right });
                assert!(free < top * 0.45, "{} tails drift at {free} of {top} for free, helm {left}/{right} every {beat} ticks", tails.len());
            }
        }
    }
}

#[test]
fn the_last_weapon_cracks_but_never_tears_off() {
    let mut rng = Rng::new(23);
    let mut pick = |count: usize| rng.next_u64() as usize % count;
    for case in 0..300 {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Flagellum, PI), (Plastid, 2.0)])]);
        let p = &mut sim.players[0];
        let weapons = [Spike, Mandible, Shock, Needler, Toxin, Sucker, Vacuole];
        for k in 0..1 + pick(3) {
            p.organs.push(OrganSlot::new(weapons[pick(weapons.len())], 1 + pick(2) as u8, k as f32 * 0.6));
        }
        for _ in 0..60 {
            p.damage_organ_at(pick(p.organs.len()), 5.0 + pick(75) as f32);
            assert!(p.organs.iter().any(|o| o.kind.is_weapon() && o.hp > 0.0), "case {case}: disarmed, left with {:?}", p.organs);
        }
        assert!(p.organs.len() == 1, "case {case}: everything else must still tear off: {:?}", p.organs);
    }
}

#[test]
fn a_heavy_blow_finishes_the_weak_and_feeds_the_killer() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)]), (Vec2::new(5.0, 0.0), 0.0, &[(Flagellum, PI)])]);
    sim.players[0].vel = Vec2::new(12.0, 0.0);
    sim.players[0].hp *= 0.4;
    sim.players[1].hp = sim.players[1].max_hp * 0.30;
    let hurt = sim.players[0].hp;
    let events = run(&mut sim, 0.6);
    assert!(events.iter().any(|e| e.kind == EVENT_CELL_DEATH && e.param_b == 2.0));
    assert!(sim.players[0].kills == 1 && sim.players[0].hp > hurt * 1.4);
}

#[test]
fn a_hole_held_to_the_end_drags_a_rival_in_and_stuns_it() {
    let hold = |seconds: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Vacuole, 0.0)]), (Vec2::new(6.5, 0.0), 0.0, &[(Plastid, 0.0)])]);
        let mut events = Vec::new();
        let (mut closest, mut stun) = (f32::MAX, 0.0_f32);
        for tick in 0..90 {
            sim.set_player_input(1, PlayerInput { inhale: (tick as f32) < seconds / DT, ..Default::default() });
            sim.step(DT);
            events.append(&mut sim.events);
            closest = closest.min((sim.players[1].pos - sim.players[0].pos).len());
            stun = stun.max(sim.players[1].stun);
        }
        (saw(&events, EVENT_COLLAPSE), saw(&events, EVENT_BLAST), closest, stun)
    };
    let (snapped, _, closest, stun) = hold(1.3);
    assert!(snapped && closest < 5.0 && stun > 0.5, "snapped {snapped} closest {closest} stun {stun}");
    let (snapped, blast, _, stun) = hold(0.7);
    assert!(!snapped && blast && stun == 0.0);
}

#[test]
fn a_cut_severs_a_bare_arm_while_a_held_organ_takes_most_and_the_arm_the_rest() {
    let slash = |arm: &[(OrganKind, f32)], cuts: usize| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, arm), (Vec2::new(12.0, 0.0), PI, &[(Spike, 0.0)])]);
        for _ in 0..cuts {
            let hand = sim.players[0].limbs.first().map_or(Vec2::ZERO, |l| l.tip);
            sim.players[1].pos = hand + Vec2::new(4.5, 0.0);
            sim.players[1].vel = Vec2::new(-14.0, 0.0);
            sim.players[1].heading = PI;
            sim.set_player_input(1, PlayerInput { aim_x: 20.0, ..Default::default() });
            run(&mut sim, 0.35);
            sim.players[0].hp = sim.players[0].max_hp;
        }
        let health = |kind: OrganKind| sim.players[0].organs.iter().find(|o| o.kind == kind).map_or(0.0, |o| o.hp_ratio());
        (health(Limb), health(Shock))
    };
    assert_eq!(slash(&[(Limb, 0.0), (Flagellum, PI)], 4).0, 0.0, "a bare arm must come off");
    let (arm, tool) = slash(&[(Limb, 0.0), (Shock, 0.0), (Flagellum, PI)], 1);
    assert!(arm < 1.0 && tool < arm, "one cut must hurt both, the tool more: arm {arm} tool {tool}");
}

#[test]
fn an_arm_cannot_reach_through_a_rock_or_a_rival() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Limb, 0.0)])]);
    let rock = Obstacle::new(ObstacleKind::Grain, Vec2::new(4.6, 0.0), DepthLayer::Pelagic.y_height(), 2.0, 0.3);
    sim.obstacles.push(rock);
    sim.set_player_input(1, PlayerInput { aim_x: 9.0, shock: true, ..Default::default() });
    for _ in 0..90 {
        sim.step(DT);
        let p = &sim.players[0];
        let o = &sim.obstacles[0];
        let buried = p.limbs[0].curve(&p.body).iter().map(|at| o.radius - (*at - o.pos).len()).fold(0.0, f32::max);
        assert!(buried < 0.35, "the arm went {buried} into the rock");
    }
}

#[test]
fn two_cells_cannot_lean_on_each_other_forever() {
    for face in [Plastid, Armor, Spike] {
        let organs: &[(OrganKind, f32)] = &[(face, 0.0), (Flagellum, PI)];
        let mut sim = pool(&[(Vec2::ZERO, 0.0, organs), (Vec2::new(6.0, 0.3), PI, organs)]);
        let (mut close, mut longest) = (0.0_f32, 0.0_f32);
        for _ in 0..360 {
            for peer in [1, 2] {
                sim.set_player_input(peer, PlayerInput { move_z: -1.0, ..Default::default() });
            }
            sim.step(DT);
            let gap = (sim.players[0].pos - sim.players[1].pos).len() - sim.players[0].radius() - sim.players[1].radius();
            close = if gap < 1.2 { close + DT } else { 0.0 };
            longest = longest.max(close);
        }
        assert!(longest > 0.05 && longest < 2.0, "{face:?} to {face:?} they leaned for {longest} s");
    }
}

#[test]
fn a_bare_stalk_is_harmless_and_only_a_mounted_organ_hurts() {
    let jab = |tool: &[(OrganKind, f32)]| {
        let kit: Vec<(OrganKind, f32)> = [(Limb, 0.0), (Flagellum, PI)].into_iter().chain(tool.iter().copied()).collect();
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &kit), (Vec2::new(5.2, 0.0), PI, &[(Plastid, FRAC_PI_2)])]);
        let (mut lost, mut stun) = (0.0_f32, 0.0_f32);
        for _ in 0..150 {
            let aim = sim.players[1].pos;
            sim.set_player_input(1, PlayerInput { aim_x: aim.x, aim_z: aim.y, shock: true, ..Default::default() });
            sim.step(DT);
            lost = lost.max(sim.players[1].max_hp - sim.players[1].hp);
            stun = stun.max(sim.players[1].stun);
        }
        (lost, stun, sim.players[0].limbs[0].thrusting())
    };
    assert_eq!(jab(&[]), (0.0, 0.0, false));
    assert_eq!(jab(&[(Armor, 0.0)]).0, 0.0);
    for tool in [Spike, Mandible, Shock, Needler] {
        let held = jab(&[(tool, 0.0)]).0;
        assert!(held > 1.0, "a held {tool:?} dealt {held}");
    }
}

#[test]
fn a_held_plate_shields_whichever_side_the_cursor_points_to() {
    let siege = |foe: &[(OrganKind, f32)], guard: f32, apart: f32, charge: bool| {
        let kit = [(Limb, 0.9), (Armor, 0.9), (Flagellum, PI)];
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &kit), (Vec2::from_angle(1.9) * apart, 1.9 - PI, foe)]);
        let mut lost = 0.0_f32;
        for tick in 0..150 {
            let (me, aim) = (sim.players[0].pos, Vec2::from_angle(guard) * 9.0);
            sim.set_player_input(1, PlayerInput { aim_x: me.x + aim.x, aim_z: me.y + aim.y, ..Default::default() });
            let go = if charge && tick > 40 { -1.0 } else { 0.0 };
            sim.set_player_input(2, PlayerInput { aim_x: me.x, aim_z: me.y, move_z: go, shock: tick > 40, ..Default::default() });
            sim.step(DT);
            lost = lost.max(sim.players[0].max_hp - sim.players[0].hp);
        }
        lost
    };
    for (name, foe, apart, charge) in [
        ("darts", &[(Needler, 0.0)][..], 8.0, false),
        ("held spike", &[(Limb, 0.0), (Spike, 0.0)][..], 6.0, false),
        ("body spike", &[(Spike, 0.0), (Flagellum, PI)][..], 8.0, true),
    ] {
        let (shielded, open) = (siege(foe, 1.9, apart, charge), siege(foe, -0.2, apart, charge));
        assert!(shielded < open * 0.5, "{name}: shielded {shielded} open {open}");
    }
}

#[test]
fn a_body_coil_never_borrows_the_reach_of_the_hand() {
    let kit: &[(OrganKind, f32)] = &[(Shock, 1.0), (Limb, 0.0), (Shock, 0.0), (Flagellum, PI)];
    let mut sim = pool(&[(Vec2::ZERO, 0.0, kit), (Vec2::new(9.5, 0.0), PI, &[(Plastid, PI)])]);
    sim.players[0].energy = 20.0;
    for _ in 0..120 {
        if sim.players[0].limbs[0].outstretched() {
            sim.players[0].energy = 100.0;
        }
        sim.set_player_input(1, PlayerInput { shock: true, aim_x: 9.5, ..Default::default() });
        sim.step(DT);
        assert_eq!(sim.players[1].hp, sim.players[1].max_hp);
    }
}

#[test]
fn a_held_coil_fires_on_contact_and_keeps_its_charge_in_empty_water() {
    let kit: &[(OrganKind, f32)] = &[(Limb, 0.0), (Shock, 0.0), (Flagellum, PI)];
    let swing = |apart: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, kit), (Vec2::new(apart, 0.0), PI, &[(Plastid, PI)])]);
        sim.set_player_input(1, PlayerInput { shock: true, aim_x: apart, ..Default::default() });
        let events = run(&mut sim, 0.5);
        (saw(&events, EVENT_SHOCK_ARC), sim.players[0].energy / sim.players[0].max_energy)
    };
    let ((miss, idle), (hit, spent)) = (swing(12.0), swing(5.2));
    assert!(!miss && idle == 1.0, "an empty swing must cost nothing: arc {miss} energy {idle}");
    assert!(hit && spent < 0.95, "contact must discharge: arc {hit} energy {spent}");
}

#[test]
fn a_held_sucker_launches_from_the_hand() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Limb, 0.0), (Sucker, 0.0), (Flagellum, PI)])]);
    sim.set_player_input(1, PlayerInput { aim_z: 9.0, ..Default::default() });
    run(&mut sim, 1.0);
    sim.set_player_input(1, PlayerInput { aim_z: 9.0, tether_toggle: true, ..Default::default() });
    sim.step(DT);
    let p = &sim.players[0];
    let (tongue, hand) = (p.tongues[0].tip, p.limbs[0].tip);
    assert!((tongue - hand).len() < 1.6 && (tongue - p.body.mount_point(0.0)).len() > 1.6, "launched at {tongue:?}, hand at {hand:?}");
}

#[test]
fn organs_never_share_a_spot_except_for_what_a_hand_holds() {
    let mut p = PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic);
    p.organs.clear();
    for kind in [Spike, Needler, Toxin, Shock, Ocellus, Limb, Mandible, Armor] {
        assert!(p.attach_or_upgrade_organ(kind, 0.0));
    }
    let limb = p.organs.iter().find(|o| o.kind == Limb).unwrap().angle_offset;
    assert!(limb == 0.0, "a hand may grow under the organ it is going to hold");
    let others: Vec<f32> = p.organs.iter().filter(|o| o.kind != Limb).map(|o| o.angle_offset).collect();
    for (i, a) in others.iter().enumerate() {
        for b in &others[i + 1..] {
            assert!(wrap_angle(a - b).abs() > 0.33, "{others:?}");
        }
    }
}

#[test]
fn an_arm_never_stretches_past_its_reach() {
    let pugilist = BUILDS.iter().position(|b| b.name == "Pugilist").unwrap();
    for seed in 0..12 {
        let mut sim = WorldSim::new(seed, GameMode::Ffa);
        for peer in 1..=3 {
            sim.add_player(-peer, true, peer as u8);
            sim.adopt_build(-peer, pugilist, 6);
            let p = &mut sim.players[peer as usize - 1];
            (p.pos, p.depth, p.y) = (Vec2::from_angle(peer as f32 * 2.1) * 6.0, DepthLayer::Pelagic, 0.0);
            p.regrow_body();
        }
        sim.unleash(HappeningKind::Upheaval);
        for tick in 0..600 {
            sim.step(1.0 / 60.0);
            for p in sim.players.iter().filter(|p| p.alive) {
                for l in &p.limbs {
                    let arm = p.organs.iter().find(|o| o.kind == Limb && o.angle_offset == l.mount).unwrap();
                    let (stretch, reach) = ((l.tip - p.body.mount_point(l.mount)).len(), p.limb_reach(arm));
                    assert!(stretch < reach * 1.5, "seed {seed} tick {tick}: an arm of {reach:.1} stretched to {stretch:.1}");
                }
            }
        }
    }
}

#[test]
fn variety_is_free_and_only_copies_of_one_organ_cost_more() {
    let markup = |organs: &[(OrganKind, f32)], kind: OrganKind| pool(&[(Vec2::ZERO, 0.0, organs)]).players[0].price(kind, 2.9) / kind.dna_cost();
    let zoo = [(Spike, 0.0), (Shock, 0.8), (Needler, -0.8), (Limb, 1.6)];
    for fresh in [Toxin, Vacuole, Sucker, Armor, Plastid] {
        assert!((markup(&zoo, fresh) - 1.0).abs() < 0.03, "{fresh:?}");
    }
    let (second, third) = (markup(&[(Needler, 0.0)], Needler), markup(&[(Needler, 0.0), (Needler, 0.8)], Needler));
    assert!(second > 1.1 && third - second > second - 1.0, "each copy must cost more than the last: {second} {third}");
    assert!(markup(&[(Flagellum, 0.0), (Flagellum, 0.8)], Flagellum) < 1.25);
}

#[test]
fn a_human_like_bot_sees_a_beat_later_than_the_ceiling() {
    let noticed = |latency: usize| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0), (Flagellum, PI)]), (Vec2::new(7.0, 0.0), PI, &[(Plastid, PI)])]);
        let bot = &mut sim.players[0];
        (bot.is_ai, bot.skill, bot.latency) = (true, 1.0, latency);
        sim.players[1].infancy = 0.0;
        run(&mut sim, 0.5);
        sim.players[1].pos = Vec2::new(0.0, 7.0);
        sim.players[1].regrow_body();
        (0..60).find(|_| {
            sim.step(DT);
            sim.players[0].input.aim_z > sim.players[0].pos.y + 3.0
        })
    };
    let (ceiling, human) = (noticed(0).unwrap(), noticed(13).unwrap());
    assert!(ceiling <= 6 && (13..=19).contains(&human), "ceiling {ceiling} ticks, human {human} ticks");
}

#[test]
fn a_ram_needs_a_burst_and_spends_it() {
    let ram = |burst: bool| {
        let kit: &[(OrganKind, f32)] = &[(Armor, 0.0), (Jet, PI), (Flagellum, 2.7), (Flagellum, -2.7)];
        let mut sim = pool(&[(Vec2::ZERO, 0.0, kit), (Vec2::new(7.0, 0.0), 0.0, &[(Plastid, 0.0)])]);
        let mut crushed = 0;
        for tick in 0..120 {
            sim.set_player_input(1, PlayerInput { move_z: -1.0, jet: burst && tick == 20, ..Default::default() });
            sim.step(DT);
            crushed += sim.events.drain(..).filter(|e| e.kind == EVENT_CRUSH).count();
        }
        (crushed, sim.players[1].max_hp - sim.players[1].hp)
    };
    assert_eq!(ram(false), (0, 0.0), "plain swimming must not crush");
    let (hits, lost) = ram(true);
    assert!(hits == 1 && lost > 12.0, "one burst is one ram: {hits} hits, {lost} damage");
}

#[test]
fn a_cocoon_mends_only_in_peace_and_never_stops_poison_or_bleeding() {
    let sealed = |aggro: f32, bleeding: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Flagellum, PI)])]);
        let p = &mut sim.players[0];
        (p.hp, p.aggro_timer, p.bleeding) = (p.max_hp * 0.5, aggro, bleeding);
        let before = p.hp;
        sim.set_player_input(1, PlayerInput { cocoon: true, ..Default::default() });
        run(&mut sim, 2.5);
        sim.players[0].hp - before
    };
    let (calm, hunted, bleeding) = (sealed(0.0, 0.0), sealed(7.0, 0.0), sealed(7.0, 10.0));
    assert!(calm > 10.0 && hunted <= 0.5 && bleeding < -2.0, "calm {calm} hunted {hunted} bleeding {bleeding}");
}

#[test]
fn every_gland_pays_for_its_own_venom() {
    let spray = |glands: &[(OrganKind, f32)]| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, glands)]);
        sim.set_player_input(1, PlayerInput { toxin_bomb: true, ..Default::default() });
        sim.step(DT);
        (sim.bombs.len(), sim.players[0].max_energy - sim.players[0].energy)
    };
    let ((one, cheap), (two, dear)) = (spray(&[(Toxin, 1.0)]), spray(&[(Toxin, 1.0), (Toxin, -1.0)]));
    assert!(one == 1 && two == 2 && dear > cheap * 1.8, "one gland {cheap}, two {dear}");
}

fn cruise(sim: &mut WorldSim, seconds: f32) -> f32 {
    sim.set_player_input(1, PlayerInput { move_z: -1.0, ..Default::default() });
    run(sim, seconds - 1.0);
    (0..60).map(|_| { sim.step(DT); sim.players[0].vel.len() / 60.0 }).sum()
}

#[test]
fn an_arm_never_enters_its_own_body_wherever_the_cursor_points() {
    for (k, mount) in [0.0, 0.7, FRAC_PI_2, 2.4, PI, -1.1].into_iter().enumerate() {
        for tool in [None, Some(Spike)] {
            let kit: Vec<(OrganKind, f32)> = [(Limb, mount), (Flagellum, PI - 0.6)].into_iter().chain(tool.map(|kind| (kind, mount))).collect();
            let mut sim = pool(&[(Vec2::ZERO, 0.4, &kit)]);
            for tick in 0..720 {
                let bearing = tick as f32 * 0.11 + k as f32;
                let span = [0.0, 0.5, 3.0, 12.0][tick / 45 % 4];
                let aim = sim.players[0].pos + Vec2::from_angle(bearing) * span;
                let steer = (tick as f32 * 0.05).sin();
                sim.set_player_input(1, PlayerInput { aim_x: aim.x, aim_z: aim.y, move_x: steer, move_z: -1.0, shock: tick % 50 < 25, jet: tick % 90 == 0, ..Default::default() });
                if tick % 200 == 199 {
                    sim.players[0].body.wound(mount + 0.3, 1.0);
                }
                sim.step(DT);
                let p = &sim.players[0];
                let (l, body) = (&p.limbs[0], &p.body);
                for joint in l.curve(body).into_iter().skip(1) {
                    assert!(!body.contains(joint), "mount {mount} tick {tick}: joint {joint:?} is inside its own body");
                }
                let gap = body.nearest_surface(l.tip).distance;
                assert!(!body.contains(l.tip) && gap > 0.1 * body.scale, "mount {mount} tick {tick}: the hand is {gap} off its own membrane");
                assert!(l.aim.abs() <= 1.151, "mount {mount} tick {tick}: the shoulder turned {}", l.aim);
            }
        }
    }
}

#[test]
fn stones_and_shells_never_spin_up_however_hard_they_are_struck() {
    let depth = DepthLayer::Pelagic.y_height();
    for kind in [ObstacleKind::Grain, ObstacleKind::Frustule] {
        for offset in [-2.0, -1.0, 1.0, 2.0] {
            let mut sim = pool(&[(Vec2::new(-6.0, offset), 0.0, &[(Armor, 0.0), (Flagellum, PI), (Flagellum, 2.7)])]);
            sim.obstacles.push(Obstacle::new(kind, Vec2::ZERO, depth, 1.8, 0.3));
            for tick in 0..600 {
                let gap = sim.obstacles[0].pos + Vec2::new(0.0, offset) - sim.players[0].pos;
                let steer = ai::steer(sim.players[0].heading, sim.players[0].ang_vel, gap.angle());
                sim.set_player_input(1, PlayerInput { move_x: steer, move_z: -1.0, ..Default::default() });
                if tick % 40 == 0 {
                    let p = &mut sim.players[0];
                    p.shove(gap.normalized() * (p.body.mass * 40.0));
                }
                sim.obstacles[0].hp = f32::MAX;
                sim.step(DT);
                let spin = sim.obstacles[0].spin;
                assert!(spin.abs() <= 3.5, "{kind:?} struck {offset} off centre spins at {spin}");
            }
        }
    }
}

#[test]
fn a_shell_spills_from_the_side_it_was_struck_on() {
    for side in [0.0, 1.3, PI, -2.0] {
        let mut sim = pool(&[]);
        sim.tick = 1;
        let at = Vec2::new(6.0, 0.0);
        sim.obstacles.push(Obstacle::new(ObstacleKind::Frustule, at, DepthLayer::Pelagic.y_height(), 1.6, 0.3));
        let struck = Vec2::from_angle(side);
        sim.chip(0, 1000.0, at + struck * 1.6);
        sim.step_obstacles(DT);
        assert!(sim.obstacles.is_empty() && sim.pickups.len() == 5);
        for morsel in &sim.pickups {
            assert!((morsel.pos - at).normalized().dot(struck) > 0.7 && morsel.vel.dot(struck) > 0.0, "struck at {side}, spilled {:?}", morsel.pos - at);
        }
        let burst = sim.events.iter().find(|e| e.kind == EVENT_SHATTER).unwrap();
        assert!((Vec2::new(burst.x, burst.z) - at).dot(struck) > 1.0);
    }
}

fn stab(sim: &mut WorldSim, mount: f32, force: f32) -> Verdict {
    let at = sim.players[1].body.mount_point(mount);
    sim.players[1].bruises.clear();
    sim.deliver(Blow { attacker: 0, victim: 1, origin: Origin::Blade(Spike), harm: Harm::Pierce, force, at })
}

#[test]
fn a_wound_opens_exactly_where_the_blow_landed_and_closes_only_by_healing() {
    let crew = |hide: &[(OrganKind, f32)]| pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0)]), (Vec2::new(9.0, 3.0), 2.1, hide)]);
    for mount in [-3.0, -1.7, -0.4, 0.0, 0.9, 2.2] {
        let mut sim = crew(&[(Plastid, FRAC_PI_2)]);
        let Verdict::Landed(dealt) = stab(&mut sim, mount, 10.0) else { panic!("the blow at {mount} must land") };
        let victim = &sim.players[1];
        assert_eq!(victim.wounds.len(), 1);
        assert!(wrap_angle(victim.wounds[0].angle - mount).abs() < 0.02, "struck at {mount}, torn at {}", victim.wounds[0].angle);
        assert!((victim.wounds[0].severity - dealt / victim.max_hp).abs() < 1e-5);
    }
    let mut sim = crew(&[(Armor, 0.0)]);
    assert!(matches!(stab(&mut sim, 0.0, 10.0), Verdict::Blocked(_)));
    assert!(sim.players[1].wounds.is_empty(), "a plate must keep the skin whole");

    let mut sim = crew(&[(Flagellum, PI)]);
    for k in 0..12 {
        stab(&mut sim, k as f32 * 0.4 - 2.4, 4.0 + k as f32);
        sim.players[1].hp = sim.players[1].max_hp * 0.4;
    }
    let severity = |sim: &WorldSim| sim.players[1].wounds.iter().map(|w| w.severity).sum::<f32>();
    let fresh = severity(&sim);
    assert_eq!(sim.players[1].wounds.len(), MAX_WOUNDS);
    run(&mut sim, 3.0);
    assert_eq!(severity(&sim), fresh, "time alone must not close a wound");
    let mut client = WorldSim::new(99, GameMode::Ffa);
    assert!(client.apply_network_snapshot(&sim.encode_network_snapshot()));
    assert!(client.players[1].wounds.iter().zip(&sim.players[1].wounds).all(|(a, b)| (a.angle - b.angle).abs() < 1e-3 && (a.severity - b.severity).abs() < 1e-3));
    sim.players[1].mend(8.0);
    let half = severity(&sim);
    assert!(half > 0.0 && half < fresh);
    sim.players[1].mend(f32::MAX);
    assert!(sim.players[1].wounds.is_empty() && sim.players[1].hp == sim.players[1].max_hp);
    stab(&mut sim, 0.5, 10.0);
    sim.players[1].respawn(Vec2::ZERO);
    assert!(sim.players[1].wounds.is_empty());
}

#[test]
fn a_cell_turns_to_the_cursor_without_swinging_back_and_holds_still_on_demand() {
    for kit in [&[(Spike, 0.0), (Flagellum, PI)][..], &[(Spike, 0.0), (Flagellum, PI), (Flagellum, 2.7), (Flagellum, -2.7)], &[(Spike, 0.0), (Flagellum, PI), (Armor, FRAC_PI_2), (Armor, -FRAC_PI_2)]] {
        for (turn, holding) in [(1.5, false), (-2.8, false), (2.8, true)] {
            let mut sim = pool(&[(Vec2::ZERO, 0.0, kit)]);
            sim.fluid.calm_water = true;
            cruise(&mut sim, 1.5);
            let mut swim = |cursor: &dyn Fn(&PlayerCell) -> Vec2, holding: bool| {
                let stroke = sim.players[0].stroke_toward(cursor(&sim.players[0]), holding);
                sim.set_player_input(1, PlayerInput { move_x: stroke.x, move_z: stroke.y, ..Default::default() });
                sim.step(DT);
                (sim.players[0].heading, sim.players[0].vel.len(), stroke)
            };
            let goal = swim(&|p| p.pos + Vec2::from_angle(p.heading) * 9.0, false).0 + turn;
            let mut best = f32::MAX;
            for tick in 0..150 {
                let error = wrap_angle(goal - swim(&|p| p.pos + Vec2::from_angle(goal) * 9.0, holding).0).abs();
                best = best.min(error);
                assert!(error < best + 0.12, "tick {tick}: the helm swung back from {best} to {error}");
                assert!(tick < 84 || error < 0.12, "tick {tick}: still {error} off the cursor");
            }
            let (_, speed, stroke) = swim(&|p| p.pos + Vec2::from_angle(goal) * 9.0, holding);
            assert!(if holding { speed < 0.8 } else { speed > 4.0 && stroke.y < -0.95 }, "holding {holding}: {speed}, {stroke:?}");
            assert_eq!(swim(&|p| p.pos + Vec2::new(0.4, 0.0), false).2, Vec2::ZERO, "a cursor on the cell itself must not jitter it");
        }
    }
}

#[test]
fn a_light_cell_outruns_and_outturns_a_heavy_one_and_each_tail_adds_less() {
    let trial = |kit: &[(OrganKind, f32)], mass: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, kit)]);
        sim.fluid.calm_water = true;
        sim.players[0].mass = mass;
        sim.players[0].recompute_derived();
        sim.players[0].regrow_body();
        let speed = cruise(&mut sim, 4.0);
        sim.set_player_input(1, PlayerInput { move_x: 1.0, ..Default::default() });
        run(&mut sim, 0.5);
        (speed, sim.players[0].ang_vel)
    };
    let (light, nimble) = trial(&[(Spike, 0.0), (Flagellum, PI)], 1.0);
    assert!((6.6..7.8).contains(&light), "a starter swims at {light}");
    let armored = [(Spike, 0.0), (Flagellum, PI), (Armor, FRAC_PI_2), (Armor, -FRAC_PI_2), (Shock, 0.6), (Toxin, -0.6)];
    for mass in [1.0, 3.0] {
        let (heavy, clumsy) = trial(&armored, mass);
        assert!((4.2..5.6).contains(&heavy) && clumsy < nimble * 0.8, "mass {mass}: {heavy} u/s, spin {clumsy} of {nimble}");
    }
    let tails = |count: usize| trial(&[(Spike, 0.0), (Flagellum, PI), (Flagellum, 2.7), (Flagellum, -2.7)][..count + 1], 1.0).0;
    let (one, two, three) = (tails(1), tails(2), tails(3));
    assert!(two > one * 1.15 && three > two * 1.08, "{one} {two} {three}");
}

#[test]
fn a_solo_match_starts_humble_and_far_from_the_player() {
    for seed in 0..24 {
        let mut sim = WorldSim::new(seed, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(3);
        let me = sim.players[0].pos;
        for bot in &sim.players[1..] {
            assert!((bot.pos - me).len() >= 28.0 && bot.dna <= 15.0 && (0.55..=0.65).contains(&bot.skill));
            assert!(bot.organs.len() == 2 && bot.organs.iter().all(|o| o.level == 1), "{} starts with {:?}", bot.build_name(), bot.organs);
            assert!(bot.organs.iter().any(|o| o.kind == Flagellum));
        }
    }
}

#[test]
fn a_bot_gives_up_a_chase_it_cannot_win_until_it_is_struck_again() {
    let hunter: &[(OrganKind, f32)] = &[(Spike, 0.0), (Flagellum, PI)];
    let mut sim = pool(&[(Vec2::new(-30.0, 0.0), 0.0, hunter), (Vec2::new(-20.0, 0.0), 0.0, &[(Flagellum, PI)])]);
    (sim.players[0].is_ai, sim.players[1].infancy) = (true, 0.0);
    let keep_ahead = |sim: &mut WorldSim, seconds: f32| {
        let mut hunted = 0.0;
        for _ in 0..(seconds / DT) as usize {
            sim.players[1].pos = sim.players[0].pos + Vec2::from_angle(sim.time * 0.3) * 10.0;
            sim.step(DT);
            hunted += if sim.players[0].quarry == 2 { DT } else { 0.0 };
        }
        hunted
    };
    let hunted = keep_ahead(&mut sim, 10.0);
    assert!((3.0..7.0).contains(&hunted) && sim.players[0].quarry == 0, "chased for {hunted} s");
    sim.harm(0, 1, 1.0, Harm::Venom);
    assert!(keep_ahead(&mut sim, 1.0) > 0.4, "a fresh wound must bring the hunter back");
    sim.players[0].truce = 0.0;
    sim.players[0].aggro_timer = 0.0;
    sim.players[1].pos = sim.players[0].pos + Vec2::new(21.0, 0.0);
    run(&mut sim, 0.5);
    assert_eq!(sim.players[0].quarry, 0, "nobody is hunted from beyond the tether");
}

#[test]
fn a_dart_drags_a_rusher_down_for_a_moment() {
    let rush = |shoot: bool| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Needler, 0.0)]), (Vec2::new(12.0, 0.0), PI, &[(Spike, 0.0), (Flagellum, PI)])]);
        sim.players[1].vel = Vec2::new(-7.0, 0.0);
        sim.set_player_input(2, PlayerInput { move_z: -1.0, ..Default::default() });
        sim.set_player_input(1, PlayerInput { shock: shoot, aim_x: 12.0, ..Default::default() });
        let mut snared = 0.0;
        for _ in 0..45 {
            sim.step(DT);
            snared += if sim.players[1].snared > 0.0 { DT } else { 0.0 };
        }
        (sim.players[1].pos.x, snared, sim.players[1].max_hp - sim.players[1].hp)
    };
    let ((free, _, _), (dragged, snared, hurt)) = (rush(false), rush(true));
    assert!(dragged > free + 0.3 && snared > 0.3, "swam to {free} freely, to {dragged} under fire, snared {snared} s");
    assert!((11.0..15.0).contains(&hurt), "one dart took {hurt}");
}

#[test]
fn letting_a_hole_go_early_throws_back_rivals_and_their_darts() {
    let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Vacuole, 0.0)]), (Vec2::new(4.2, 0.0), PI, &[(Plastid, PI)])]);
    sim.set_player_input(1, PlayerInput { inhale: true, ..Default::default() });
    run(&mut sim, 0.3);
    sim.darts.push(Dart { owner_peer: 2, pos: Vec2::new(0.0, 3.0), y: 0.0, vel: Vec2::new(0.0, -20.0), ttl: 0.4, damage: 10.0, charged: false, homing: false, payload: None });
    sim.set_player_input(1, PlayerInput::default());
    sim.step(DT);
    assert!(sim.darts[0].owner_peer == 1 && sim.darts[0].vel.y > 15.0, "{:?}", sim.darts[0]);
    assert!(sim.players[1].vel.x > 2.0, "the rival drifts at {:?}", sim.players[1].vel);
}

#[test]
fn a_light_lancer_reels_off_a_plate_and_a_heavy_one_less() {
    let charge = |mass: f32| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Spike, 0.0), (Flagellum, PI)]), (Vec2::new(5.0, 0.0), PI, &[(Armor, 0.0)])]);
        sim.players[0].mass = mass;
        sim.players[0].recompute_derived();
        sim.players[0].regrow_body();
        sim.players[0].vel = Vec2::new(8.0, 0.0);
        let (mut back, mut stun) = (0.0_f32, 0.0_f32);
        for _ in 0..40 {
            sim.step(DT);
            (back, stun) = (back.max(-sim.players[0].vel.x), stun.max(sim.players[0].stun));
        }
        (back, stun)
    };
    let ((light, stun), (heavy, _)) = (charge(1.0), charge(6.0));
    assert!(light > 4.0 && light > heavy * 1.3 && stun > 0.2, "light {light}, heavy {heavy}, stun {stun}");
}

#[test]
fn a_wall_slam_stuns_a_knocked_cell() {
    let slam = |rim: bool, speed: f32, knocked: bool| {
        let mut sim = pool(&[(Vec2::ZERO, 0.0, &[(Plastid, PI)]), (Vec2::new(0.0, 20.0), 0.0, &[(Plastid, PI)])]);
        let start = if rim { sim.arena_radius - 3.0 } else { 10.0 };
        if !rim {
            sim.obstacles.push(Obstacle::new(ObstacleKind::Grain, Vec2::new(start + 5.0, 0.0), DepthLayer::Pelagic.y_height(), 3.0, 0.3));
        }
        sim.players[0].pos = Vec2::new(start, 0.0);
        sim.players[0].regrow_body();
        let mass = sim.players[0].body.mass;
        sim.players[0].shove(Vec2::new(speed * mass, 0.0));
        if knocked {
            sim.harm(0, 1, 1.0, Harm::Blast);
        }
        (0..60).fold(0.0_f32, |stun, _| {
            sim.step(DT);
            stun.max(sim.players[0].stun)
        })
    };
    for rim in [false, true] {
        assert_eq!(slam(rim, 14.0, true), 0.35, "rim {rim}");
        assert_eq!(slam(rim, 14.0, false), 0.0, "nobody knocked it, rim {rim}");
        assert_eq!(slam(rim, 4.0, true), 0.0, "a soft bump, rim {rim}");
    }
}
