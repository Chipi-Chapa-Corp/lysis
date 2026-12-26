use crate::body::{TAIL_POINTS, segment_hits_disc, span};
use crate::combat::{Harm, LAYER_REACH};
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
const HOOK_SPEED: f32 = 26.0;
const HOOK_BITE: f32 = 0.24;
const HOOK_FLASH: f32 = 0.65;
const HOOK_FORCE: f32 = 15.0;
const HOOK_TOLL: f32 = 0.85;
const CHUNK_AMOUNT: f32 = 0.36;
const CHUNK_VALUE: f32 = 10.0;
const CHUNK_REACH: f32 = 0.45;
const CHUNK_KNOCK_REACH: f32 = 0.9;
const CHUNK_DRIFT: f32 = 5.0;
const JAW_REACH: f32 = 0.55;
const STOLEN_CLOSURE: f32 = 0.28;
const STOLEN_HEALTH: f32 = 0.25;
const ROPE_CUT_REACH: f32 = 0.65;
const ROPE_RAM_REACH: f32 = 0.85;
const ENGULFED_PICKUP: f32 = 9.0;
const SEVERED_RELOAD: f32 = 4.5;
const SEVERED_WOUND: f32 = 0.46;
const SEVERED_FLASH: f32 = 0.9;
const SEVERED_SPRAY: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Flying,
    Returning,
    Cell { peer: i32, mount: f32 },
    Prey(usize),
    Food,
    Rock { seed: f32, bearing: f32 },
    Carry { donor_peer: i32 },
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
    fn recall(&mut self) {
        if !matches!(self.grip, Grip::Carry { .. }) {
            self.grip = Grip::Returning;
        }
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

pub fn hook_range(level: u8) -> f32 {
    8.5 + level as f32 * 0.6
}

fn casts_line(kind: OrganKind) -> bool {
    matches!(kind, OrganKind::Sucker | OrganKind::Mandible)
}

impl WorldSim {
    pub(crate) fn toggle_tongues(&mut self, idx: usize) {
        let p = &self.players[idx];
        if !p.tongues.is_empty() {
            self.players[idx].tongues.iter_mut().for_each(Tongue::recall);
            return;
        }
        if p.tongue_cooldown > 0.0 || p.stun > 0.0 {
            return;
        }
        let graft = p.organs.iter().any(|o| o.kind == OrganKind::Mandible);
        let (caster, speed) = if graft { (OrganKind::Mandible, HOOK_SPEED) } else { (OrganKind::Sucker, LAUNCH_SPEED) };
        let launched: Vec<Tongue> = p
            .organs
            .iter()
            .filter(|o| o.kind == caster)
            .map(|o| {
                let (tip, out) = (p.cup(o.angle_offset), p.sucker(o.angle_offset).out);
                let target = if graft { self.hook_target(idx, tip, hook_range(o.level)) } else { self.tongue_target(idx, tip, out, tongue_range(o.level)) };
                let aim = target.map_or(out, |at| (at - tip).normalized());
                let vel = p.vel + aim * speed;
                Tongue { mount: o.angle_offset, level: o.level, tip, vel, grip: Grip::Flying, length: 0.0, age: 0.0 }
            })
            .collect();
        for t in &launched {
            self.events.push(SimEvent::at(EVENT_TONGUE_LAUNCH, t.tip, self.players[idx].y, t.vel.angle(), 0.0));
        }
        self.players[idx].tongues = launched;
    }

    fn rivals(&self, idx: usize) -> impl Iterator<Item = &PlayerCell> {
        let y = self.players[idx].y;
        let hostile = move |&(i, p): &(usize, &PlayerCell)| i != idx && p.alive && (p.y - y).abs() < LAYER_REACH && !self.are_friends(idx, i);
        self.players.iter().enumerate().filter(hostile).map(|(_, p)| p)
    }

    fn hook_target(&self, idx: usize, from: Vec2, range: f32) -> Option<Vec2> {
        let input = &self.players[idx].input;
        let cursor = Vec2::new(input.aim_x, input.aim_z);
        let gap = |at: &Vec2| (*at - from).len();
        let aimed = self.rivals(idx).any(|p| (p.pos - cursor).len() < p.radius()) && gap(&cursor) < range;
        if aimed {
            return Some(cursor);
        }
        self.rivals(idx).map(|p| p.body.nearest_surface(from).point).filter(|at| gap(at) < range).min_by(|a, b| gap(a).total_cmp(&gap(b)))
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
        let me = &self.players[idx];
        let cursor = Vec2::new(me.input.aim_x, me.input.aim_z);
        let rocks = || self.obstacles.iter().filter(|o| o.kind == ObstacleKind::Grain && (o.y - y).abs() < 4.2);
        let rind = |o: &Obstacle| o.pos + (from - o.pos).normalized() * o.radius;
        let aimed = nearest(&mut rocks().filter(|o| (cursor - o.pos).len() < o.radius + ROCK_AIM).map(rind));
        aimed.or_else(|| nearest(&mut self.rivals(idx).map(|p| p.body.nearest_surface(from).point)))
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
            if tongues.is_empty() || !self.players[idx].alive {
                continue;
            }
            tongues.retain_mut(|t| {
                t.age += dt;
                if self.players[idx].stun > 0.0 {
                    t.recall();
                }
                self.step_tongue(idx, t, dt);
                let p = &self.players[idx];
                let root = p.cup(t.mount);
                if p.jaw_at(t.mount) && self.rope_cut(idx, root, t.tip) {
                    self.sever(idx, t);
                    return false;
                }
                t.grip != Grip::Returning || (t.tip - root).len() > 0.5
            });
            let p = &mut self.players[idx];
            if tongues.is_empty() {
                p.tongue_cooldown = p.tongue_cooldown.max(RELOAD_SECONDS);
            }
            p.tongues = tongues;
        }
        self.step_held_grafts();
    }

    fn hostile_dart_near(&self, idx: usize, from: Vec2, to: Vec2, reach: f32) -> bool {
        let p = &self.players[idx];
        self.darts.iter().any(|d| {
            let friendly = self.players.iter().position(|q| q.peer_id == d.owner_peer).is_some_and(|owner| owner == idx || self.are_friends(idx, owner));
            !friendly && (d.y - p.y).abs() < LAYER_REACH && segment_hits_disc(from, to, d.pos, reach)
        })
    }

    fn rope_cut(&self, idx: usize, root: Vec2, tip: Vec2) -> bool {
        if (tip - root).len() <= JAW_REACH {
            return false;
        }
        let crosses = |at: Vec2, reach: f32| segment_hits_disc(root, tip, at, reach);
        let sliced = self.rivals(idx).any(|p| {
            let rammed = p.lunge > 0.0 && crosses(p.body.mount_point(0.0), ROPE_RAM_REACH);
            rammed
                || p.body.rods.iter().filter(|rod| rod.sharp).any(|rod| {
                    let (base, point) = span(&p.body, rod);
                    crosses((base + point) * 0.5, ROPE_CUT_REACH) || crosses(point, ROPE_CUT_REACH)
                })
        });
        sliced || self.hostile_dart_near(idx, root, tip, ROPE_CUT_REACH)
    }

    fn sever(&mut self, idx: usize, t: &Tongue) {
        let p = &mut self.players[idx];
        let (root, out, y, peer) = (p.cup(t.mount), p.sucker(t.mount).out, p.y, p.peer_id);
        p.tongue_cooldown = SEVERED_RELOAD;
        p.body.wound(t.mount, SEVERED_WOUND);
        p.hit_flash = SEVERED_FLASH;
        self.events.push(SimEvent::at(EVENT_CHITIN_CRACK, root, y, SEVERED_WOUND, peer as f32));
        self.spawn_flesh(root, y, out * SEVERED_SPRAY, CHUNK_VALUE);
        if matches!(t.grip, Grip::Carry { .. }) {
            self.drop_chunk(t.tip, y, Vec2::ZERO);
        }
    }

    fn drop_chunk(&mut self, at: Vec2, y: f32, vel: Vec2) {
        self.spawn_pickup(PickupKind::Heal, OrganKind::Flagellum, at, y, vel, CHUNK_VALUE);
    }

    fn stitch(&mut self, idx: usize, graft: HeldGraft) -> bool {
        let p = &mut self.players[idx];
        let sewn = p.patch_deepest(graft.donor_peer, graft.amount);
        if sewn {
            self.events.push(SimEvent::at(EVENT_ENGULF, p.cup(graft.mount), p.y, p.peer_id as f32, ENGULFED_PICKUP));
        }
        sewn
    }

    fn step_held_grafts(&mut self) {
        for idx in self.turns() {
            let p = &self.players[idx];
            let Some(held) = p.held_graft.filter(|_| p.alive) else { continue };
            let (pos, y) = (p.pos, p.y);
            if !p.jaw_at(held.mount) {
                self.players[idx].held_graft = None;
                self.drop_chunk(pos, y, Vec2::ZERO);
                continue;
            }
            let (chunk, out, stunned) = (p.cup(held.mount), p.sucker(held.mount).out, p.stun > 0.0);
            if self.stitch(idx, held) {
                self.players[idx].held_graft = None;
                continue;
            }
            let thief = self
                .players
                .iter_mut()
                .enumerate()
                .find(|(i, q)| *i != idx && q.alive && (q.y - y).abs() < LAYER_REACH && (q.pos - chunk).len() < q.radius() + CHUNK_REACH);
            if let Some((_, q)) = thief {
                q.body.heal(STOLEN_CLOSURE);
                q.mend(q.max_hp * STOLEN_HEALTH);
                self.events.push(SimEvent::at(EVENT_ENGULF, chunk, y, q.peer_id as f32, ENGULFED_PICKUP));
                self.players[idx].held_graft = None;
            } else if stunned || self.hostile_dart_near(idx, chunk, chunk, CHUNK_KNOCK_REACH) {
                self.players[idx].held_graft = None;
                self.events.push(SimEvent::at(EVENT_CHITIN_CRACK, chunk, y, held.amount, self.players[idx].peer_id as f32));
                self.drop_chunk(chunk + out * 0.6, y, out * CHUNK_DRIFT);
            }
        }
    }

    fn step_tongue(&mut self, idx: usize, t: &mut Tongue, dt: f32) {
        let root = self.players[idx].cup(t.mount);
        let (peer, y) = (self.players[idx].peer_id, self.players[idx].y);
        match t.grip {
            Grip::Flying => {
                t.tip += t.vel * dt;
                let range = if self.players[idx].jaw_at(t.mount) {
                    self.hook(idx, t);
                    hook_range(t.level)
                } else {
                    self.catch(idx, t);
                    tongue_range(t.level)
                };
                if t.grip == Grip::Flying && (t.tip - root).len() > range {
                    t.grip = Grip::Returning;
                }
                t.length = (t.tip - root).len();
            }
            Grip::Returning | Grip::Carry { .. } => {
                let back = root - t.tip;
                t.tip += back.clamp_len(RETURN_SPEED * dt) + self.players[idx].vel * dt;
                if let Grip::Carry { donor_peer } = t.grip
                    && (t.tip - root).len() <= JAW_REACH
                {
                    let graft = HeldGraft { mount: t.mount, donor_peer, amount: CHUNK_AMOUNT };
                    if !self.stitch(idx, graft) {
                        self.players[idx].held_graft = Some(graft);
                    }
                    (t.grip, t.tip) = (Grip::Returning, root);
                }
            }
            Grip::Cell { peer: held, mount } => {
                let Some(other) = self.players.iter().position(|p| p.peer_id == held && p.alive && (p.y - y).abs() < 4.2) else {
                    t.grip = Grip::Returning;
                    return;
                };
                t.tip = self.players[other].body.mount_point(mount);
                let taut = t.tip - root;
                if t.age > HOLD_SECONDS || taut.len() > tongue_range(t.level) * OVERSTRETCH {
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

    fn hook(&mut self, idx: usize, t: &mut Tongue) {
        let y = self.players[idx].y;
        let hit = self.rivals(idx).find(|p| p.grace <= 0.0 && p.body.contains(t.tip)).map(|p| p.peer_id);
        let Some(p) = self.players.iter_mut().find(|p| Some(p.peer_id) == hit) else { return };
        let mount = p.body.nearest_surface(t.tip).mount();
        let facing = p.body.mount_dir(mount).angle();
        t.age = 0.0;
        if p.find_covering_organ(mount, true, false).is_some() {
            t.grip = Grip::Returning;
            self.events.push(SimEvent::at(EVENT_BLOCK_CLANG, t.tip, y, 1.0, facing));
            return;
        }
        p.body.wound(mount, HOOK_BITE);
        p.hit_flash = HOOK_FLASH;
        p.hp = p.hp.min(p.max_hp * (1.0 - p.body.max_wound() * HOOK_TOLL));
        t.grip = Grip::Carry { donor_peer: p.peer_id };
        self.events.push(SimEvent::at(EVENT_PIERCE, t.tip, y, HOOK_FORCE, facing));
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

    pub fn jaw_at(&self, mount: f32) -> bool {
        self.organs.iter().any(|o| o.kind == OrganKind::Mandible && o.angle_offset == mount)
    }

    fn sucker(&self, mount: f32) -> Socket {
        self.socket(self.organs.iter().position(|o| casts_line(o.kind) && o.angle_offset == mount).unwrap())
    }

    fn cup(&self, mount: f32) -> Vec2 {
        let socket = self.sucker(mount);
        socket.at + socket.out * (CUP_REACH * self.body.scale)
    }

    pub(crate) fn sync_tongues(&mut self) {
        let organs = &self.organs;
        self.tongues.retain(|t| organs.iter().any(|o| casts_line(o.kind) && o.angle_offset == t.mount));
    }

    fn tug(&mut self, at: Vec2, impulse: Vec2) {
        self.body.apply_impulse(at, impulse);
        self.follow_body();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Dart;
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

    fn jaws() -> WorldSim {
        let mut sim = hunter();
        let p = &mut sim.players[0];
        p.organs = vec![OrganSlot::new(OrganKind::Mandible, 1, FRAC_PI_2)];
        p.recompute_derived();
        p.regrow_body();
        sim
    }

    fn face(sim: &mut WorldSim, at: Vec2, organ: OrganKind) {
        sim.add_player(2, false, 2);
        let q = &mut sim.players[1];
        (q.pos, q.depth, q.y, q.grace) = (at, DepthLayer::Pelagic, 0.0, 0.0);
        q.organs = vec![OrganSlot::new(organ, 1, -FRAC_PI_2)];
        q.recompute_derived();
        q.regrow_body();
    }

    fn holding() -> (WorldSim, Vec2) {
        let mut sim = jaws();
        sim.players[0].held_graft = Some(HeldGraft { mount: FRAC_PI_2, donor_peer: 2, amount: CHUNK_AMOUNT });
        let chunk = sim.players[0].cup(FRAC_PI_2);
        (sim, chunk)
    }

    fn dart(owner_peer: i32, pos: Vec2, y: f32) -> Dart {
        Dart { owner_peer, pos, y, vel: Vec2::ZERO, ttl: 1.0, damage: 1.0, charged: false, homing: false, payload: None }
    }

    fn saw(sim: &WorldSim, kind: u8) -> bool {
        sim.events.iter().any(|e| e.kind == kind)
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
            face(&mut sim, Vec2::new(0.0, 5.6), if armored { OrganKind::Armor } else { OrganKind::Flagellum });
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

    #[test]
    fn jaws_hook_patches_wounded_user_with_donor_color() {
        let hooked = |organ: OrganKind| {
            let mut sim = jaws();
            face(&mut sim, Vec2::new(0.0, 7.0), organ);
            sim.players[0].body.wound(PI, 0.7);
            let before = sim.players[0].deepest_wound().1;
            fire(&mut sim, 1.0);
            let closed = before - sim.players[0].deepest_wound().1;
            (sim, closed)
        };
        let (sim, closed) = hooked(OrganKind::Flagellum);
        let (me, donor) = (&sim.players[0], &sim.players[1]);
        assert!(me.patches.iter().map(|patch| patch.donor_peer).eq([2]) && me.held_graft.is_none());
        assert!(closed > 0.2, "closed {closed}");
        assert!(donor.body.max_wound() > 0.15 && donor.hp < donor.max_hp * 0.9, "bite {}, hp {}/{}", donor.body.max_wound(), donor.hp, donor.max_hp);
        assert!(saw(&sim, EVENT_PIERCE) && saw(&sim, EVENT_ENGULF));

        let (sim, _) = hooked(OrganKind::Armor);
        assert!(sim.players[0].patches.is_empty() && sim.players[1].body.max_wound() == 0.0 && saw(&sim, EVENT_BLOCK_CLANG));
    }

    #[test]
    fn jaws_hook_holds_chunk_when_healthy_and_auto_patches_once_wounded() {
        let mut sim = jaws();
        face(&mut sim, Vec2::new(0.0, 7.0), OrganKind::Flagellum);
        fire(&mut sim, 0.0);
        while !matches!(sim.players[0].tongues[0].grip, Grip::Carry { .. }) {
            sim.step(1.0 / 60.0);
        }
        sim.toggle_tongues(0);
        for _ in 0..60 {
            sim.step(1.0 / 60.0);
        }
        let me = &mut sim.players[0];
        assert_eq!(me.held_graft, Some(HeldGraft { mount: FRAC_PI_2, donor_peer: 2, amount: CHUNK_AMOUNT }));
        assert!(me.tongues.is_empty() && me.patches.is_empty());
        me.body.wound(PI, 0.7);
        sim.events.clear();
        sim.step_tongues(1.0 / 60.0);
        let me = &sim.players[0];
        assert!(me.held_graft.is_none() && me.patches.iter().map(|patch| patch.donor_peer).eq([2]) && saw(&sim, EVENT_ENGULF));
    }

    #[test]
    fn running_into_a_held_chunk_steals_and_heals_the_rival() {
        let stolen = |gap: f32| {
            let (mut sim, chunk) = holding();
            face(&mut sim, chunk + Vec2::new(0.0, gap), OrganKind::Flagellum);
            let q = &mut sim.players[1];
            q.body.wound(FRAC_PI_2, 0.5);
            q.hp = q.max_hp * 0.4;
            let wound = q.body.max_wound();
            sim.step_tongues(1.0 / 60.0);
            let q = &sim.players[1];
            (sim.players[0].held_graft.is_none(), q.hp / q.max_hp, wound - q.body.max_wound(), saw(&sim, EVENT_ENGULF))
        };
        let (gone, health, closed, engulfed) = stolen(1.5);
        assert!(gone && engulfed && (health - 0.65).abs() < 1e-3 && (closed - STOLEN_CLOSURE).abs() < 1e-3, "health {health}, closed {closed}");
        assert_eq!(stolen(4.0), (false, 0.4, 0.0, false));
    }

    #[test]
    fn stunning_or_hitting_held_chunk_knocks_it_into_water_as_heal() {
        let knocked = |disturb: &dyn Fn(&mut WorldSim, Vec2)| {
            let (mut sim, chunk) = holding();
            disturb(&mut sim, chunk);
            sim.step_tongues(1.0 / 60.0);
            let healing = sim.pickups.iter().filter(|k| k.kind == PickupKind::Heal && k.vel.y > 4.0).count();
            (sim.players[0].held_graft.is_none(), healing, saw(&sim, EVENT_CHITIN_CRACK))
        };
        let shot = |owner: i32| move |sim: &mut WorldSim, chunk: Vec2| sim.darts.push(dart(owner, chunk + Vec2::new(0.8, 0.0), sim.players[0].y));
        assert_eq!(knocked(&|sim, _| sim.players[0].stun = 0.5), (true, 1, true));
        assert_eq!(knocked(&shot(2)), (true, 1, true));
        assert_eq!(knocked(&shot(1)), (false, 0, false));
    }

    #[test]
    fn cutting_extended_jaws_rope_severs_it_and_tears_meat_from_owner() {
        let meddled = |grip: Grip, meddle: &dyn Fn(&mut WorldSim, Vec2)| {
            let mut sim = jaws();
            fire(&mut sim, 0.2);
            sim.players[0].tongues[0].grip = grip;
            let middle = (sim.players[0].cup(FRAC_PI_2) + sim.players[0].tongues[0].tip) * 0.5;
            meddle(&mut sim, middle);
            sim.step_tongues(1.0 / 60.0);
            sim
        };
        let shot = |sim: &mut WorldSim, middle: Vec2| sim.darts.push(dart(2, middle, sim.players[0].y));
        let beside = |organ: OrganKind, lunge: f32| {
            move |sim: &mut WorldSim, middle: Vec2| {
                face(sim, middle - Vec2::new(2.0, 0.0), organ);
                let q = &mut sim.players[1];
                q.organs[0].angle_offset = 0.0;
                q.lunge = lunge;
                q.regrow_body();
            }
        };
        let cutters: [&dyn Fn(&mut WorldSim, Vec2); 3] = [&shot, &beside(OrganKind::Spike, 0.0), &beside(OrganKind::Flagellum, 0.3)];
        for (i, cutter) in cutters.into_iter().enumerate() {
            for (grip, orbs) in [(Grip::Flying, 0), (Grip::Carry { donor_peer: 2 }, 1)] {
                let sim = meddled(grip, cutter);
                let me = &sim.players[0];
                let dropped = |kind: PickupKind| sim.pickups.iter().filter(|k| k.kind == kind).count();
                assert!(me.tongues.is_empty() && me.tongue_cooldown == SEVERED_RELOAD, "cutter {i}, {grip:?}");
                assert!(me.body.wound_at(FRAC_PI_2) > 0.3 && me.hit_flash == SEVERED_FLASH && saw(&sim, EVENT_CHITIN_CRACK));
                assert_eq!((dropped(PickupKind::Flesh), dropped(PickupKind::Heal)), (1, orbs));
            }
        }
        let sim = meddled(Grip::Flying, &beside(OrganKind::Flagellum, 0.0));
        assert!(sim.players[0].tongues.len() == 1 && sim.players[0].body.max_wound() == 0.0, "a blunt idle rival must not cut the rope");
    }
}
