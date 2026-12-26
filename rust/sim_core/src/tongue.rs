use crate::body::TAIL_POINTS;
use crate::combat::Harm;
use crate::genome::Mutation;
use crate::limb::Socket;
use crate::terrain::{Obstacle, ObstacleKind};
use crate::types::*;
use crate::world::*;

const LAUNCH_SPEED: f32 = 24.0;
const RETURN_SPEED: f32 = 19.0;
const REEL_SPEED: f32 = 6.5;
const SHORTEST: f32 = 0.35;
const CUP_REACH: f32 = 0.62;
const TENSION: f32 = 70.0;
const TENSION_DAMPING: f32 = 5.0;
const FOOD_HAUL: f32 = 11.0;
const HOLD_SECONDS: f32 = 3.2;
pub const RELOAD_SECONDS: f32 = 2.2;
const OVERSTRETCH: f32 = 1.5;
const DRAIN_PER_SECOND: f32 = 17.0;
const DRAIN_KEPT: f32 = 0.6;
const SORE_PER_SECOND: f32 = 0.30;
const FORWARD_CONE: f32 = 0.15;
const SLING_SECONDS: f32 = 1.4;
const SLING_PULL: f32 = 46.0;
const SLING_RELEASE: f32 = 1.4;
const SLING_CLEARANCE: f32 = 0.6;
const ROCK_AIM: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Flying,
    Returning,
    Cell { peer: i32, mount: f32 },
    Prey(usize),
    Food,
    Rock { seed: f32, bearing: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Tongue {
    pub mount: f32,
    pub level: u8,
    pub tip: Vec2,
    pub vel: Vec2,
    pub grip: Grip,
    pub length: f32,
    pub age: f32,
}

impl Tongue {
    fn range(&self) -> f32 {
        tongue_range(self.level)
    }

    pub fn curve(&self, cell: &PlayerCell, time: f32) -> [Vec2; TAIL_POINTS] {
        let socket = cell.sucker(self.mount);
        let root = socket.at + socket.out * (CUP_REACH * 0.4 * cell.body.scale);
        let reach = self.tip - root;
        let slack = if matches!(self.grip, Grip::Flying | Grip::Returning) { 0.10 } else { 0.025 };
        core::array::from_fn(|i| {
            let u = i as f32 / (TAIL_POINTS - 1) as f32;
            let sway = (u * 9.0 - time * 14.0).sin() * (u * core::f32::consts::PI).sin() * slack;
            root + reach * u + reach.perp() * sway
        })
    }
}

pub fn tongue_range(level: u8) -> f32 {
    5.4 + level as f32 * 0.6
}



impl WorldSim {
    pub(crate) fn toggle_tongues(&mut self, idx: usize) {
        let p = &self.players[idx];
        if !p.tongues.is_empty() {
            self.players[idx].tongues.iter_mut().for_each(|t| t.grip = Grip::Returning);
            return;
        }
        if p.tongue_cooldown > 0.0 || p.stun > 0.0 {
            return;
        }
        let launched: Vec<Tongue> = p
            .organs
            .iter()
            .filter(|o| o.kind == OrganKind::Sucker)
            .map(|o| {
                let (tip, out) = (p.cup(o.angle_offset), p.sucker(o.angle_offset).out);
                let aim = self.tongue_target(idx, tip, out, tongue_range(o.level)).map_or(out, |at| (at - tip).normalized());
                let vel = p.vel + aim * LAUNCH_SPEED;
                Tongue { mount: o.angle_offset, level: o.level, tip, vel, grip: Grip::Flying, length: 0.0, age: 0.0 }
            })
            .collect();
        for t in &launched {
            self.events.push(SimEvent::at(EVENT_TONGUE_LAUNCH, t.tip, self.players[idx].y, t.vel.angle(), 0.0));
        }
        self.players[idx].tongues = launched;
    }

    fn tongue_target(&self, idx: usize, from: Vec2, out: Vec2, range: f32) -> Option<Vec2> {
        let y = self.players[idx].y;
        let nearest = |spots: &mut dyn Iterator<Item = Vec2>| {
            spots
                .filter(|at| {
                    let away = *at - from;
                    away.len() < range && away.dot(out) > away.len() * FORWARD_CONE
                })
                .min_by(|a, b| (*a - from).len_sq().total_cmp(&(*b - from).len_sq()))
        };
        let rivals = (0..self.players.len()).filter(|&i| i != idx && self.players[i].alive && !self.are_friends(idx, i));
        let me = &self.players[idx];
        let cursor = Vec2::new(me.input.aim_x, me.input.aim_z);
        let rocks = || self.obstacles.iter().filter(|o| o.kind == ObstacleKind::Grain && (o.y - y).abs() < 4.2);
        let rind = |o: &Obstacle| o.pos + (from - o.pos).normalized() * o.radius;
        let aimed = nearest(&mut rocks().filter(|o| (cursor - o.pos).len() < o.radius + ROCK_AIM).map(rind));
        aimed.or_else(|| nearest(&mut rivals.filter(|&i| (self.players[i].y - y).abs() < 4.2).map(|i| self.players[i].body.nearest_surface(from).point)))
            .or_else(|| {
                let prey = self.primitives.iter().filter(|m| m.active && m.captor == 0 && (m.y - y).abs() < 4.2).map(|m| m.pos);
                let food = self.pickups.iter().filter(|k| k.captor == 0 && (k.y - y).abs() < 4.2).map(|k| k.pos);
                nearest(&mut prey.chain(food))
            })
            .or_else(|| nearest(&mut rocks().map(rind)))
    }

    pub(crate) fn step_tongues(&mut self, dt: f32) {
        for idx in self.turns() {
            let mut tongues = core::mem::take(&mut self.players[idx].tongues);
            if tongues.is_empty() {
                continue;
            }
            if !self.players[idx].alive {
                continue;
            }
            for t in &mut tongues {
                t.age += dt;
                if self.players[idx].stun > 0.0 {
                    t.grip = Grip::Returning;
                }
                self.step_tongue(idx, t, dt);
            }
            let p = &mut self.players[idx];
            tongues.retain(|t| t.grip != Grip::Returning || (t.tip - p.cup(t.mount)).len() > 0.5);
            if tongues.is_empty() {
                p.tongue_cooldown = RELOAD_SECONDS;
            }
            p.tongues = tongues;
        }
    }

    fn step_tongue(&mut self, idx: usize, t: &mut Tongue, dt: f32) {
        let root = self.players[idx].cup(t.mount);
        let (peer, y) = (self.players[idx].peer_id, self.players[idx].y);
        match t.grip {
            Grip::Flying => {
                t.tip += t.vel * dt;
                self.catch(idx, t);
                if t.grip == Grip::Flying && (t.tip - root).len() > t.range() {
                    t.grip = Grip::Returning;
                }
                t.length = (t.tip - root).len();
            }
            Grip::Returning => {
                let back = root - t.tip;
                t.tip += back.clamp_len(RETURN_SPEED * dt) + self.players[idx].vel * dt;
            }
            Grip::Cell { peer: held, mount } => {
                let Some(other) = self.players.iter().position(|p| p.peer_id == held && p.alive && (p.y - y).abs() < 4.2) else {
                    t.grip = Grip::Returning;
                    return;
                };
                t.tip = self.players[other].body.mount_point(mount);
                let taut = t.tip - root;
                if t.age > HOLD_SECONDS || taut.len() > t.range() * OVERSTRETCH {
                    t.grip = Grip::Returning;
                    return;
                }
                t.length = (t.length - REEL_SPEED * dt).max(SHORTEST);
                let along = taut.normalized();
                let apart = (self.players[other].body.mount_velocity(mount) - self.players[idx].body.mount_velocity(t.mount)).dot(along);
                let pull = ((taut.len() - t.length) * TENSION + apart * TENSION_DAMPING).max(0.0).min(TENSION);
                let base = self.players[idx].body.mount_point(t.mount);
                self.players[idx].tug(base, along * (pull * dt));
                self.players[other].tug(t.tip, -along * (pull * dt));
                if !self.are_friends(idx, other) {
                    self.drain(idx, other, mount, t.level, dt);
                }
            }
            Grip::Prey(i) => {
                let mut m = self.primitives[i].clone();
                if !m.active || m.captor != 0 || t.age > HOLD_SECONDS {
                    t.grip = Grip::Returning;
                    return;
                }
                t.tip = m.pos;
                m.stun = 0.3;
                m.vel = self.players[idx].vel + (root - m.pos).normalized() * FOOD_HAUL;
                if (root - m.pos).len() < m.radius + 0.35 {
                    if m.radius <= self.players[idx].gape() {
                        self.engulf(peer, &mut m);
                    } else if m.chewed == 0.0 {
                        self.nibble(peer, &mut m);
                    }
                }
                self.primitives[i] = m;
            }
            Grip::Food => {
                let tip = t.tip;
                let near = |k: &Pickup| if k.captor == 0 && (k.y - y).abs() < 4.2 { (k.pos - tip).len() } else { f32::MAX };
                let Some(i) = (0..self.pickups.len()).min_by(|&a, &b| near(&self.pickups[a]).total_cmp(&near(&self.pickups[b]))) else {
                    t.grip = Grip::Returning;
                    return;
                };
                let mut k = self.pickups[i].clone();
                if near(&k) > 1.0 || t.age > HOLD_SECONDS {
                    t.grip = Grip::Returning;
                    return;
                }
                t.tip = k.pos;
                k.vel = self.players[idx].vel + (root - k.pos).normalized() * FOOD_HAUL;
                if (root - k.pos).len() < k.size() + 0.35 {
                    self.devour(peer, &mut k);
                    t.grip = Grip::Returning;
                }
                self.pickups[i] = k;
            }
            Grip::Rock { seed, bearing } => {
                let Some(o) = self.obstacles.iter_mut().find(|o| o.seed == seed) else {
                    t.grip = Grip::Returning;
                    return;
                };
                t.tip = o.pos + Vec2::from_angle(o.angle + bearing) * o.radius;
                let me = &mut self.players[idx];
                let gap = o.pos - me.pos;
                let side = gap.normalized().perp();
                let lean = if me.vel.dot(side) < 0.0 { -1.0 } else { 1.0 };
                let flank = gap + side * (lean * (o.radius + me.radius() + SLING_CLEARANCE));
                let passed = flank.len() < SLING_RELEASE || me.vel.dot(flank) < 0.0 && t.age > 0.25;
                if t.age > SLING_SECONDS || passed {
                    t.grip = Grip::Returning;
                    return;
                }
                let pull = flank.normalized() * (SLING_PULL * me.body.mass * dt);
                me.shove(pull);
                o.shove(pull * -1.0, peer);
            }
        }
    }

    fn catch(&mut self, idx: usize, t: &mut Tongue) {
        let y = self.players[idx].y;
        let hit = self.players.iter().enumerate().find(|(i, p)| *i != idx && p.alive && (p.y - y).abs() < 4.2 && p.body.contains(t.tip));
        if let Some((_, p)) = hit {
            let mount = p.body.nearest_surface(t.tip).mount();
            let plated = p.find_covering_organ(mount, true, false).is_some();
            t.grip = if plated { Grip::Returning } else { Grip::Cell { peer: p.peer_id, mount } };
        } else if let Some(i) = self
            .primitives
            .iter()
            .position(|m| m.active && m.captor == 0 && (m.y - y).abs() < 4.2 && (m.pos - t.tip).len() < m.radius + 0.2)
        {
            t.grip = Grip::Prey(i);
        } else if self.pickups.iter().any(|k| k.captor == 0 && (k.y - y).abs() < 4.2 && (k.pos - t.tip).len() < k.size() + 0.3) {
            t.grip = Grip::Food;
        } else if let Some(o) = self.obstacles.iter().find(|o| o.kind == ObstacleKind::Grain && (o.y - y).abs() < 4.2 && (o.pos - t.tip).len() < o.radius) {
            t.grip = Grip::Rock { seed: o.seed, bearing: (t.tip - o.pos).angle() - o.angle };
        }
        if t.grip != Grip::Flying {
            t.age = 0.0;
            self.events.push(SimEvent::at(EVENT_TONGUE_LATCH, t.tip, y, if t.grip == Grip::Returning { 0.0 } else { 1.0 }, 0.0));
        }
    }

    fn drain(&mut self, idx: usize, other: usize, mount: f32, level: u8, dt: f32) {
        let me = &mut self.players[idx];
        me.wear(OrganKind::Sucker, 0.015 * dt);
        let thirst = me.organ_power(OrganKind::Sucker) / me.organs.iter().filter(|o| o.kind == OrganKind::Sucker).map(|o| o.level as f32).sum::<f32>();
        let barbs = if me.mutated(Mutation::Barbs) { 1.8 } else { 1.0 };
        let sip = DRAIN_PER_SECOND * (1.0 + (level as f32 - 1.0) * 0.35) * thirst * barbs * dt;
        let drunk = self.harm(other, idx, sip, Harm::Drain);
        self.players[other].body.wound(mount, SORE_PER_SECOND * dt);
        let me = &mut self.players[idx];
        me.mend(drunk * DRAIN_KEPT);
    }
}

impl PlayerCell {
    pub fn holds(&self, peer: i32) -> bool {
        self.tongues.iter().any(|t| matches!(t.grip, Grip::Cell { peer: held, .. } if held == peer))
    }

    fn sucker(&self, mount: f32) -> Socket {
        self.socket(self.organs.iter().position(|o| o.kind == OrganKind::Sucker && o.angle_offset == mount).unwrap())
    }

    fn cup(&self, mount: f32) -> Vec2 {
        let socket = self.sucker(mount);
        socket.at + socket.out * (CUP_REACH * self.body.scale)
    }

    pub(crate) fn sync_tongues(&mut self) {
        let organs = &self.organs;
        self.tongues.retain(|t| organs.iter().any(|o| o.kind == OrganKind::Sucker && o.angle_offset == t.mount));
    }

    fn tug(&mut self, at: Vec2, impulse: Vec2) {
        self.body.apply_impulse(at, impulse);
        self.follow_body();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::{FRAC_PI_2, PI};

    fn hunter() -> WorldSim {
        let mut sim = WorldSim::new(21, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.pickups.clear();
        sim.primitives.clear();
        let p = &mut sim.players[0];
        p.organs = vec![OrganSlot::new(OrganKind::Sucker, 1, FRAC_PI_2)];
        p.recompute_derived();
        sim
    }

    fn fire(sim: &mut WorldSim, seconds: f32) {
        sim.set_player_input(1, PlayerInput { tether_toggle: true, ..Default::default() });
        sim.step(1.0 / 60.0);
        sim.set_player_input(1, PlayerInput::default());
        for _ in 0..(seconds * 60.0) as usize {
            sim.step(1.0 / 60.0);
        }
    }

    #[test]
    fn tongue_hauls_food_from_the_flank_into_the_cell() {
        let mut sim = hunter();
        sim.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, Vec2::new(0.5, 5.5), 0.0, Vec2::ZERO, 12.0);
        let dna = sim.players[0].dna;
        fire(&mut sim, 1.5);
        assert!(sim.players[0].dna > dna, "food must arrive through the sucker");
        assert_eq!(sim.pickups.first().map(|k| k.captor), Some(1));
    }

    #[test]
    fn tongue_drags_and_drinks_a_rival_but_slips_off_armor_and_lets_go() {
        let caught = |armored: bool| {
            let mut sim = hunter();
            sim.add_player(2, false, 2);
            let q = &mut sim.players[1];
            (q.pos, q.depth, q.y, q.grace) = (Vec2::new(0.0, 5.6), DepthLayer::Pelagic, 0.0, 0.0);
            q.organs = vec![OrganSlot::new(if armored { OrganKind::Armor } else { OrganKind::Flagellum }, 1, -FRAC_PI_2)];
            q.recompute_derived();
            q.regrow_body();
            let (hp, gap) = (sim.players[1].hp, 5.6);
            fire(&mut sim, 2.0);
            let moved = gap - (sim.players[1].pos - sim.players[0].pos).len();
            let lost = hp - sim.players[1].hp;
            for _ in 0..240 {
                sim.step(1.0 / 60.0);
            }
            assert!(sim.players[0].tongues.is_empty(), "a tongue must not hold forever");
            (moved, lost)
        };
        let (moved, lost) = caught(false);
        assert!(moved > 1.0 && lost > 4.0, "moved {moved}, drank {lost}");
        let (moved, lost) = caught(true);
        assert!(moved.abs() < 0.3 && lost == 0.0, "armor: moved {moved}, drank {lost}");
    }

    #[test]
    fn a_tongue_on_a_rock_slings_the_cell_past_it() {
        let mut sim = hunter();
        sim.obstacles.clear();
        sim.fluid.calm_water = true;
        let y = sim.players[0].y;
        sim.obstacles.push(Obstacle::new(ObstacleKind::Grain, Vec2::new(0.4, 9.0), y, 3.0, 0.3));
        sim.players[0].pos = Vec2::ZERO;
        fire(&mut sim, 0.1);
        let (mut gripped, mut fastest, mut farthest) = (false, 0.0_f32, 0.0_f32);
        for _ in 0..110 {
            sim.step(1.0 / 60.0);
            let p = &sim.players[0];
            gripped |= p.tongues.iter().any(|t| matches!(t.grip, Grip::Rock { .. }));
            (fastest, farthest) = (fastest.max(p.vel.len()), farthest.max(p.pos.y));
        }
        assert!(gripped && fastest > 9.0 && farthest > 9.0, "gripped {gripped}, {fastest} u/s, reached {farthest}");
        assert!(sim.players[0].tongues.is_empty());
    }

    #[test]
    fn tongue_without_suckers_never_appears() {
        let mut sim = hunter();
        sim.players[0].organs = vec![OrganSlot::new(OrganKind::Flagellum, 1, PI)];
        fire(&mut sim, 0.1);
        assert!(sim.players[0].tongues.is_empty());
    }
}
