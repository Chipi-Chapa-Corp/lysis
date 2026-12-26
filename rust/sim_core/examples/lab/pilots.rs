use super::{Dice, DT};
use sim_core::ai::{decide_input, steer, AiContext, EnemySnapshot};
use sim_core::*;
use std::collections::VecDeque;

const SCRIPT_PACE: u64 = 12;
const LONGEST_DELAY: usize = 32;
const STALL_BELOW: f32 = 0.6;
const STALL_UNTIL: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflexes {
    pub delay: usize,
    pub pace: u64,
    pub tremor: f32,
}

impl Reflexes {
    pub const CEILING: Self = Self { delay: 0, pace: 2, tremor: 0.0 };
    pub const HUMAN: Self = Self { delay: 13, pace: 6, tremor: 0.06 };
    pub const SLOW: Self = Self { delay: 21, pace: 12, tremor: 0.15 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pilot {
    Bot,
    Mind(Reflexes),
    Rusher,
    Turret,
    Spinner(f32),
    Kiter,
    Staller,
    Tapper,
}

#[derive(Clone)]
struct Glimpse {
    enemies: Vec<EnemySnapshot>,
    bombs: Vec<SporeBomb>,
    darts: Vec<Dart>,
}

pub struct Cockpit {
    pilots: Vec<(i32, Pilot)>,
    past: VecDeque<Glimpse>,
    dice: Dice,
}

impl Cockpit {
    pub fn new(seed: u64, pilots: Vec<(i32, Pilot)>) -> Self {
        Self { pilots, past: VecDeque::new(), dice: Dice(seed ^ 0xC0C4) }
    }

    pub fn drive(&mut self, sim: &mut WorldSim) {
        if self.pilots.iter().any(|(_, pilot)| matches!(pilot, Pilot::Mind(_))) {
            let enemies = sim.players.iter().filter(|p| p.alive).map(EnemySnapshot::from_cell).collect();
            self.past.push_front(Glimpse { enemies, bombs: sim.bombs.clone(), darts: sim.darts.clone() });
            self.past.truncate(LONGEST_DELAY);
        }
        for (peer, pilot) in self.pilots.clone() {
            match pilot {
                Pilot::Bot => {}
                Pilot::Mind(reflexes) => self.think(sim, peer, reflexes),
                script => script.act(sim, peer),
            }
        }
    }

    fn think(&mut self, sim: &mut WorldSim, peer: i32, reflexes: Reflexes) {
        let slot = sim.players.iter().position(|p| p.peer_id == peer).unwrap();
        let me = &mut sim.players[slot];
        if !me.alive {
            return;
        }
        (me.input.tether_toggle, me.input.absorb) = (false, false);
        if let Some(helm) = me.helm {
            me.input.move_x = steer(me.heading, me.ang_vel, helm);
        }
        if !(sim.tick + me.whim as u64).is_multiple_of(reflexes.pace) {
            return;
        }
        let seen = reflexes.delay.min(self.past.len() - 1);
        let mut glimpse = self.past[seen].clone();
        let elapsed = seen as f32 * DT;
        glimpse.enemies.iter_mut().for_each(|e| e.pos += e.vel * elapsed);
        glimpse.darts.iter_mut().for_each(|d| d.pos += d.vel * elapsed);
        let ctx = AiContext {
            time: sim.time,
            mode: sim.mode,
            phase: sim.phase,
            arena_radius: sim.arena_radius,
            enemies: &glimpse.enemies,
            pickups: &sim.pickups,
            primitives: &sim.primitives,
            bombs: &glimpse.bombs,
            darts: &glimpse.darts,
            obstacles: &sim.obstacles,
        };
        let me = &sim.players[slot];
        let (mut input, mut helm) = decide_input(me, &ctx);
        let aim = Vec2::new(input.aim_x, input.aim_z) - me.pos;
        let shaken = me.pos + Vec2::from_angle(aim.angle() + self.dice.bell() * reflexes.tremor) * aim.len();
        (input.aim_x, input.aim_z) = (shaken.x, shaken.y);
        helm = helm.map(|goal| goal + self.dice.bell() * reflexes.tremor);
        (sim.players[slot].input, sim.players[slot].helm) = (input, helm);
    }
}

impl Pilot {
    fn act(self, sim: &mut WorldSim, peer: i32) {
        let slot = sim.players.iter().position(|p| p.peer_id == peer).unwrap();
        if !sim.tick.is_multiple_of(SCRIPT_PACE) {
            let me = &mut sim.players[slot];
            (me.input.jet, me.input.tether_toggle) = (false, false);
            me.input.shock &= self != Self::Tapper;
            if let Some(goal) = me.helm.filter(|_| !matches!(self, Self::Spinner(_))) {
                me.input.move_x = steer(me.heading, me.ang_vel, goal);
            }
            return;
        }
        let me = &sim.players[slot];
        let level = |p: &&PlayerCell| p.peer_id != peer && p.alive && (p.y - me.y).abs() < combat::LAYER_REACH;
        let Some(prey) = sim.players.iter().filter(level).min_by(|a, b| (a.pos - me.pos).len_sq().total_cmp(&(b.pos - me.pos).len_sq())) else {
            sim.set_player_input(peer, PlayerInput { move_z: -1.0, move_x: 0.3, ..Default::default() });
            return;
        };
        let gap = prey.pos - me.pos;
        let fleeing = self == Self::Kiter;
        let goal = if fleeing { gap * -1.0 } else { gap }.angle();
        let lead = prey.pos + prey.vel * (gap.len() / combat::DART_SPEED);
        let healing = self == Self::Staller && me.hp_ratio() < if me.cocoon_active { STALL_UNTIL } else { STALL_BELOW };
        let input = PlayerInput {
            move_x: if let Self::Spinner(_) = self { 1.0 } else { steer(me.heading, me.ang_vel, goal) },
            move_z: match self {
                Self::Turret => 0.0,
                Self::Kiter if gap.len() > 13.0 => 0.0,
                Self::Spinner(throttle) => -throttle,
                _ => -1.0,
            },
            aim_x: lead.x,
            aim_z: lead.y,
            jet: self != Self::Turret && gap.len() < 9.0,
            shock: gap.len() < 16.0,
            toxin_bomb: gap.len() < 7.0,
            tether_toggle: gap.len() < 5.0 && sim.tick.is_multiple_of(SCRIPT_PACE * 3),
            cocoon: healing,
            absorb: true,
            ..Default::default()
        };
        sim.players[slot].input = input;
        sim.players[slot].helm = Some(goal);
    }
}
