use crate::body::{rotate, segment_hits_disc, span, COIL_LENGTH, TAIL_POINTS};
use crate::genome::{Mutation, Synergy, LIVE_ARC};
use crate::hit::{temper, Blow, Origin, Verdict, FAN_ARC};
use crate::limb::{Limb, Socket};
use crate::terrain::ObstacleKind;
use crate::types::*;
use crate::world::*;

pub const LAYER_REACH: f32 = 4.2;

const EXPOSURE_SECONDS: f32 = 4.0;
const HEAT_PER_KIND: f32 = 0.10;
const CASCADE_KINDS: usize = 3;
const CASCADE_RELOAD: f32 = 7.0;
const CASCADE_DAMAGE: f32 = 7.0;
const BERSERK: f32 = 1.25;

const RIPOSTE: f32 = 1.45;
const AMBUSH: f32 = 1.5;
const CRIT_PER_EYE: f32 = 0.11;
const HARPOON: f32 = 2.0;
const SPRINT: f32 = 2.4;
const UNDERTOW: f32 = 1.9;
const SERRATED: f32 = 1.25;

const SHOCK_ENERGY: f32 = 28.0;
const PARALYSIS: f32 = 0.75;
const JOLT: f32 = 0.15;
const HAND_COIL_ENERGY: f32 = 15.0;
const HAND_COIL_RELOAD: f32 = 1.3;
const HAND_COIL_GAP: f32 = 0.9;
const HAND_JOLT: f32 = 0.32;
const PALSY: f32 = 0.30;
const PINNED: f32 = 0.9;
const CHAIN_RANGE: f32 = 6.5;
const CHAIN_JUMPS: usize = 2;

pub(crate) const STORM_MIN_PUFFS: usize = 7;
pub(crate) const STORM_SPARK: f32 = 1.8;
pub(crate) const STORM_GATHER: f32 = 7.5;
const STORM_BURNS: f32 = 0.6;
const STORM_PUSH: f32 = 9.0;
const STORM_AFTERGLOW: f32 = 0.3;

const PARRY_WINDOW: f32 = 0.34;
const PARRY_RELOAD: f32 = 2.4;
const PARRY_REWARD_RELOAD: f32 = 0.7;
const FAN_GAP: f32 = 0.45;
const FAN_REACH: f32 = 0.5;
const PARRY_ENERGY: f32 = 10.0;
const PARRY_STUN: f32 = 0.55;
const BARE_PARRY_WINDOW: f32 = 0.25;
const BARE_PARRY_RELOAD: f32 = 1.15;
const BARE_PARRY_STUN: f32 = 0.60;
const PARRY_SHOVE: f32 = 6.5;
const PARRY_BOUNCE: f32 = 0.25;
const BURST_LOCKOUT: f32 = 0.50;
const RIPOSTE_SECONDS: f32 = 2.2;

const INHALE_FULL: f32 = 1.1;
const INHALE_ENERGY: f32 = 15.0;
const INHALE_REACH: f32 = 9.5;
const INHALE_PULL: f32 = 66.0;
const INHALE_CURRENT: f32 = 26.0;
const LEAST_BLAST: f32 = 0.35;
const GUST: f32 = 11.0;
const INHALE_SWIRL: f32 = 0.12;
const INHALE_BRACE: f32 = 9.0;
const HOLE_GAP: f32 = 1.5;
const COLLAPSE_REACH: f32 = 2.2;
const COLLAPSE_STUN: f32 = 0.9;
const FIZZLE_DAMAGE: f32 = 5.0;
const VACUOLE_RELOAD: f32 = 3.4;
const MONSOON_PUFFS: usize = 16;

pub const DART_SPEED: f32 = 34.0;
const HOMING: f32 = 1.3;
const DART_LIFETIME: f32 = 0.52;
pub(crate) const DART_RANGE: f32 = DART_SPEED * DART_LIFETIME * 0.8;
pub(crate) const DART_ENERGY: f32 = 18.0;
const RECOIL: f32 = 5.0;
const RECOIL_TOP_SPEED: f32 = 7.0;
const RECOIL_LEVERAGE: f32 = 0.35;
const SURF_KICK: f32 = 11.5;
const SURF_TOP_SPEED: f32 = 14.5;
const DART_PRIME: f32 = 0.40;
const DART_SPENT: f32 = 0.45;
const HELD_SWIVEL: f32 = 0.20;
const DART_RELOAD: f32 = 0.70;
const BARREL_HASTE: f32 = 0.35;
const DART_SWIVEL: f32 = 0.90;
const DART_LENGTH: f32 = 0.55;
const RAILGUN_SHARE: f32 = 1.4;

const CAPSULE_ENERGY: f32 = 5.0;
const CAPSULE_PUFFS: usize = 3;
const CAPSULE_SPRAY: f32 = 2.0;
const CAPSULE_GLAND: f32 = 1.0;
const CAPSULE_SPARK: f32 = 7.0;
const CAPSULE_SPARK_REACH: f32 = 1.6;
const CAPSULE_STUN: f32 = 0.25;
const CAPSULE_CRUSH: f32 = 1.5;
const CAPSULE_PULL: f32 = 7.0;
const CAPSULE_PULL_REACH: f32 = 3.6;
const CAPSULE_BLOCKED: f32 = 0.5;

const ZAP_ENERGY: f32 = 6.0;
const ZAP_GAP: f32 = 0.42;
const STATIC_AT_REST: f32 = 0.62;
const STATIC_PER_SPEED: f32 = 0.11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Harm {
    Pierce,
    Bite,
    Venom,
    Shock,
    Dart,
    Blast,
    Drain,
    Crush,
}

pub const HARMS: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub dealt: [f32; HARMS],
    pub by_fist: f32,
    pub by_held_tool: f32,
    pub taken: f32,
    pub deaths: u32,
    pub cascades: u32,
    pub parries: u32,
}

impl Ledger {
    pub fn total(&self) -> f32 {
        self.dealt.iter().sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Payload {
    Toxin,
    Shock,
    Vacuole,
}

impl Payload {
    const fn brewed_by(kind: OrganKind) -> Option<Self> {
        match kind {
            OrganKind::Toxin => Some(Self::Toxin),
            OrganKind::Shock => Some(Self::Shock),
            OrganKind::Vacuole => Some(Self::Vacuole),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Dart {
    pub owner_peer: i32,
    pub pos: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub ttl: f32,
    pub damage: f32,
    pub charged: bool,
    pub homing: bool,
    pub payload: Option<Payload>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WaveKind {
    Blast,
    Storm,
    Cascade,
    Parry,
    Collapse,
}

impl WaveKind {
    pub const ALL: [Self; 5] = [Self::Blast, Self::Storm, Self::Cascade, Self::Parry, Self::Collapse];
}

#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub kind: WaveKind,
    pub pos: Vec2,
    pub y: f32,
    pub reach: f32,
    pub age: f32,
}

pub const WAVE_SECONDS: f32 = 0.7;

struct Shock {
    shooter: usize,
    slots: Vec<usize>,
    origin: Origin,
    damage: f32,
    power: f32,
    range: f32,
    jolt: f32,
}

impl Dart {
    pub fn bite(&self) -> f32 {
        self.damage * (DART_SPENT + (1.0 - DART_SPENT) * (self.ttl / (DART_LIFETIME * DART_PRIME)).min(1.0))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Cell(usize),
    Prey(usize),
}

impl PlayerCell {
    pub fn grounded(&self, slot: usize) -> bool {
        let coil = &self.organs[slot];
        coil.kind == OrganKind::Shock
            && !self.on_limb(slot)
            && self.organs.iter().enumerate().any(|(plate, o)| {
                o.kind == OrganKind::Armor && !self.on_limb(plate) && wrap_angle(o.angle_offset - coil.angle_offset).abs() < LIVE_ARC
            })
    }

    pub fn capsule(&self, barrel: usize) -> Option<Payload> {
        let gap = |o: &OrganSlot| wrap_angle(o.angle_offset - self.organs[barrel].angle_offset).abs();
        let glands = self.organs.iter().filter_map(|o| Payload::brewed_by(o.kind).map(|payload| (payload, gap(o))));
        glands.filter(|(_, gap)| *gap < LIVE_ARC).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(payload, _)| payload)
    }

    fn recoil(&mut self, muzzle: Vec2, along: Vec2) {
        let back = along * -1.0;
        let (kick, top_speed, leverage) = if self.input.free_move {
            (SURF_KICK * self.vigor() * self.body.mass, SURF_TOP_SPEED, 0.0)
        } else {
            (RECOIL, RECOIL_TOP_SPEED, RECOIL_LEVERAGE)
        };
        let room = (top_speed - self.vel.dot(back)).max(0.0);
        let impulse = back * kick.min(room * self.body.mass);
        let com = self.body.com;
        self.body.apply_impulse(com + (muzzle - com) * leverage, impulse);
        self.follow_body();
    }

    fn return_angle(&self, from: Vec2) -> f32 {
        let toward = (from - self.pos).angle();
        let off = |fan: &f32| wrap_angle(fan - toward).abs();
        let fan = self.fans().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
        let aim = (Vec2::new(self.input.aim_x, self.input.aim_z) - from).angle();
        fan + wrap_angle(aim - fan).clamp(-FAN_ARC, FAN_ARC)
    }

    fn bare_guard(&self) -> Option<Socket> {
        let nose = || Socket { at: self.body.mount_point(0.0), out: self.body.mount_dir(0.0), vel: self.body.mount_velocity(0.0) };
        (self.organ_power(OrganKind::Reflexor) == 0.0).then(nose)
    }

    fn charge(&self) -> Option<(Vec2, Vec2)> {
        (self.lunge > 0.0 || self.ramming > 0.0).then(|| (self.pos, self.body.mount_point(0.0)))
    }

    fn reward_parry(&mut self) {
        (self.parry, self.parry_hit) = (0.0, true);
        self.parry_cooldown = PARRY_REWARD_RELOAD;
        self.riposte = RIPOSTE_SECONDS;
        self.energy = (self.energy + PARRY_ENERGY * 1.5).min(self.max_energy);
        self.ledger.parries += 1;
    }

    pub(crate) fn wear(&mut self, kind: OrganKind, effort: f32) {
        self.organs.iter_mut().filter(|o| o.kind == kind).for_each(|o| o.wear(effort));
    }

    pub fn hole(&self) -> Vec2 {
        let slot = self.organs.iter().position(|o| o.kind == OrganKind::Vacuole).unwrap();
        let socket = self.socket(slot);
        socket.at + socket.out * (HOLE_GAP * self.body.scale)
    }

    pub fn free_coils(&self) -> f32 {
        let free = |slot: &usize| self.organs[*slot].kind == OrganKind::Shock && !self.grounded(*slot) && !self.on_limb(*slot);
        (0..self.organs.len()).filter(free).map(|slot| self.organs[slot].power()).sum()
    }

    pub fn hand_reach(&self, limb: &Limb) -> f32 {
        let grasp = match self.tool_on(limb).map(|slot| self.organs[slot].kind) {
            Some(OrganKind::Shock) => HAND_COIL_GAP + COIL_LENGTH,
            Some(kind) => kind.rod().map_or(0.0, |(length, _, _)| length),
            None => 0.25,
        };
        self.limb_reach(&self.organs[self.arm_slot(limb)]) + grasp * self.body.scale
    }

    pub fn suction(&self) -> f32 {
        self.inhale / INHALE_FULL
    }

    pub fn helplessness(&self) -> f32 {
        (self.stun / PALSY).min(1.0)
    }

    pub(crate) fn exposed_to(&self, attacker: &PlayerCell) -> f32 {
        self.helplessness().max(if attacker.grabs(self.peer_id) { PINNED } else { 0.0 })
    }

    fn nearness(&self, pos: Vec2, y: f32, reach: f32) -> Option<f32> {
        if !self.alive || (self.y - y).abs() > LAYER_REACH {
            return None;
        }
        let gap = self.body.nearest_surface(pos).distance;
        (gap <= reach).then(|| 1.0 - 0.6 * gap / reach)
    }

    fn scorch(&mut self, force: f32, push: f32, from: Vec2) {
        self.endure(self.max_hp * temper(force / self.max_hp), Harm::Shock, from);
        self.shove((self.pos - from).normalized() * (self.body.mass * push));
    }

    fn coil_haste(&self) -> f32 {
        if self.wired(Synergy::Photovolt) { 0.72 } else { 1.0 }
    }

    fn spark_tip(&self, slot: usize) -> Vec2 {
        let socket = self.socket(slot);
        socket.at + socket.out * (COIL_LENGTH * self.body.scale)
    }
}

pub(crate) fn coil_range(power: f32) -> f32 {
    4.2 + power * 0.65
}

pub(crate) fn storm_reach(fuel: f32) -> f32 {
    (4.2 + fuel * 0.11).min(8.5)
}

impl WorldSim {
    pub(crate) fn heat(&self, victim: usize, attacker: usize, kind: Harm) -> f32 {
        let (v, a) = (&self.players[victim], &self.players[attacker]);
        let others = v.exposure.iter().enumerate().filter(|(k, left)| *k != kind as usize && **left > 0.0).count();
        let mut heat = 1.0 + HEAT_PER_KIND * others as f32;
        if a.mutated(Mutation::Berserk) {
            heat *= BERSERK;
        }
        if v.mutated(Mutation::Berserk) {
            heat *= 1.0 + (BERSERK - 1.0) * 0.6;
        }
        heat
    }

    pub(crate) fn credit(&mut self, victim: usize, attacker: usize, dealt: f32, kind: Harm) {
        let a = &mut self.players[attacker];
        a.ledger.dealt[kind as usize] += dealt;
        (a.infancy, a.grace) = (0.0, 0.0);
        if a.mutated(Mutation::Leech) {
            a.mend(dealt * 0.18);
        }
        let peer = a.peer_id;
        let v = &mut self.players[victim];
        v.ledger.taken += dealt;
        v.last_attacker_peer = peer;
        v.aggro_timer = 7.0;
        v.exposure[kind as usize] = EXPOSURE_SECONDS;
        if dealt > FIZZLE_DAMAGE {
            self.fumble(victim);
        }
        let v = &mut self.players[victim];
        let kinds = v.exposure.iter().filter(|left| **left > 0.0).count();
        if kinds < CASCADE_KINDS || v.cascade_cooldown > 0.0 {
            return;
        }
        v.cascade_cooldown = CASCADE_RELOAD;
        let burst = CASCADE_DAMAGE + kinds as f32 * 1.6;
        v.hp -= burst;
        v.hit_flash = 1.0;
        v.ledger.taken += burst;
        let worst = (0..crate::body::NODES).max_by(|&i, &j| v.body.wounds[i].total_cmp(&v.body.wounds[j])).unwrap();
        v.body.wound(crate::body::node_mount(worst), 0.5);
        let (pos, y) = (v.pos, v.y);
        let a = &mut self.players[attacker];
        a.ledger.dealt[kind as usize] += burst;
        a.ledger.cascades += 1;
        self.wave(WaveKind::Cascade, pos, y, 3.4);
        self.events.push(SimEvent::at(EVENT_CASCADE, pos, y, kinds as f32, peer as f32));
    }

    pub(crate) fn fumble(&mut self, victim: usize) {
        let v = &mut self.players[victim];
        if v.inhale > 0.0 {
            (v.inhale, v.vacuole_cooldown) = (0.0, VACUOLE_RELOAD * 0.5);
        }
    }

    pub(crate) fn harm(&mut self, victim: usize, attacker: usize, amount: f32, kind: Harm) -> f32 {
        if self.players[victim].grace > 0.0 {
            return 0.0;
        }
        let dealt = amount * self.heat(victim, attacker, kind);
        let v = &mut self.players[victim];
        v.hp -= dealt;
        v.hit_flash = v.hit_flash.max((dealt * 0.08).clamp(0.25, 1.0));
        self.credit(victim, attacker, dealt, kind);
        dealt
    }

    pub(crate) fn wave(&mut self, kind: WaveKind, pos: Vec2, y: f32, reach: f32) {
        self.waves.push(Wave { kind, pos, y, reach, age: 0.0 });
    }

    pub(crate) fn melee_heat(&self, victim: usize, attacker: usize, kind: OrganKind) -> f32 {
        let (v, a) = (&self.players[victim], &self.players[attacker]);
        let mut heat = 1.0 + CRIT_PER_EYE * a.organ_power(OrganKind::Ocellus) * if a.mutated(Mutation::ThirdEye) { 2.0 } else { 1.0 };
        if a.riposte > 0.0 {
            heat *= RIPOSTE;
        }
        if a.ambush > 0.0 {
            heat *= AMBUSH;
        }
        if a.surge > 0.0 {
            heat *= SPRINT;
        }
        if a.wired(Synergy::Harpoon) && a.holds(v.peer_id) {
            heat *= HARPOON;
        }
        if kind == OrganKind::Mandible && a.wired(Synergy::Undertow) {
            heat *= 1.0 + (UNDERTOW - 1.0) * v.helplessness();
        }
        if kind == OrganKind::Spike && a.mutated(Mutation::Serrated) {
            heat *= SERRATED;
        }
        heat
    }

    pub(crate) fn try_parry(&mut self, idx: usize) {
        let p = &mut self.players[idx];
        if p.was_parrying && p.parry <= 0.0 {
            (p.was_parrying, p.parry_hit) = (false, false);
        }
        let power = p.organ_power(OrganKind::Reflexor);
        let bare = power == 0.0;
        let (window, reload) = if bare {
            (BARE_PARRY_WINDOW, BARE_PARRY_RELOAD)
        } else {
            (PARRY_WINDOW * (0.85 + 0.15 * power) * if p.mutated(Mutation::Mirror) { 1.5 } else { 1.0 }, PARRY_RELOAD)
        };
        if !p.input.parry || p.parry_cooldown > 0.0 || p.energy < PARRY_ENERGY || p.stun > 0.0 {
            return;
        }
        p.energy -= PARRY_ENERGY;
        (p.parry, p.parry_cooldown, p.parry_hit, p.was_parrying) = (window, reload, false, true);
        if bare {
            p.lunge = p.lunge.max(0.0);
        }
    }

    pub(crate) fn catch_blades(&mut self, idx: usize) {
        if self.players[idx].parry <= 0.0 {
            return;
        }
        for i in 0..self.players.len() {
            let (d, a) = (&self.players[idx], &self.players[i]);
            if i == idx || !a.alive || a.stun > 0.0 || (a.y - d.y).abs() > LAYER_REACH || self.are_friends(idx, i) {
                continue;
            }
            let bare = d.bare_guard();
            let charge = bare.and_then(|_| a.charge());
            let fans = (0..d.organs.len()).filter(|&slot| d.organs[slot].kind == OrganKind::Reflexor).map(|slot| d.socket(slot)).chain(bare);
            let caught = fans.map(|fan| (fan, fan.at + fan.out * (FAN_GAP * d.body.scale))).find(|(_, center)| {
                let blades = a.body.rods.iter().filter(|rod| rod.sharp).map(|rod| span(&a.body, rod));
                blades.chain(charge).any(|(root, tip)| segment_hits_disc(root, tip, *center, FAN_REACH * d.body.scale))
            });
            if let Some((fan, center)) = caught {
                let closing = (a.vel - d.vel).dot(fan.out * -1.0).max(0.0);
                self.repel(idx, i, center, closing);
            }
        }
    }

    pub(crate) fn repel(&mut self, defender: usize, attacker: usize, at: Vec2, fury: f32) {
        let d = &mut self.players[defender];
        let power = d.organ_power(OrganKind::Reflexor);
        let (strength, stun) = if power == 0.0 { (1.0, BARE_PARRY_STUN) } else { (power * if d.mutated(Mutation::Mirror) { 1.6 } else { 1.0 }, PARRY_STUN) };
        d.reward_parry();
        d.wear(OrganKind::Reflexor, 0.06);
        let (pos, vel, y, bastion) = (d.pos, d.vel, d.y, d.wired(Synergy::Bastion));
        let a = &mut self.players[attacker];
        a.stun = a.stun.max(stun);
        let away = (a.pos - pos).normalized();
        let closing = (vel - a.vel).dot(away).max(0.0);
        a.shove(away * (a.body.mass * (closing * (1.0 + PARRY_BOUNCE) + PARRY_SHOVE)));
        a.was_charging |= a.charge > 0.0;
        (a.lunge, a.dash_timer, a.burst_speed, a.charge) = (0.0, 0.0, 0.0, 0.0);
        a.lunge_cooldown = a.lunge_cooldown.max(BURST_LOCKOUT);
        let force = (8.5 + fury * 0.65) * strength.sqrt();
        self.deliver(Blow { attacker: defender, victim: attacker, origin: Origin::Counter, harm: Harm::Crush, force, at });
        self.wave(WaveKind::Parry, at, y, 2.6);
        self.events.push(SimEvent::at(EVENT_PARRY, at, y, 1.0, self.players[defender].peer_id as f32));
        if bastion {
            self.blast(defender, 0.6);
        }
    }

    pub(crate) fn step_inhale(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        let power = p.organ_power(OrganKind::Vacuole);
        if power == 0.0 {
            p.inhale = 0.0;
            return;
        }
        let holding = p.input.inhale && p.stun <= 0.0 && p.vacuole_cooldown <= 0.0 && p.energy > 1.0;
        if !holding {
            if p.inhale > 0.0 {
                let charge = (p.inhale / INHALE_FULL).min(1.0);
                p.inhale = 0.0;
                p.vacuole_cooldown = VACUOLE_RELOAD;
                p.wear(OrganKind::Vacuole, 0.03);
                self.blast(idx, charge.max(LEAST_BLAST));
            }
            return;
        }
        p.inhale += dt;
        p.energy -= INHALE_ENERGY * dt;
        let horizon = if p.mutated(Mutation::EventHorizon) { 1.45 } else { 1.0 };
        let reach = INHALE_REACH * horizon * (0.9 + 0.1 * power);
        let pull = INHALE_PULL * horizon * (0.7 + 0.3 * power);
        let charge = p.inhale / INHALE_FULL;
        if charge >= 1.0 {
            self.collapse(idx, power);
            return;
        }
        let brace = p.vel * (-INHALE_BRACE * dt * p.body.mass);
        p.shove(brace);
        let (pos, y) = (p.hole(), p.y);
        self.fluid.inject_vortex(pos, reach, 0.0, INHALE_CURRENT * (0.4 + 0.6 * charge) * dt);
        let drag = |at: Vec2, h: f32| {
            let gap = pos - at;
            if (h - y).abs() > LAYER_REACH || gap.len() > reach {
                return Vec2::ZERO;
            }
            let toward = gap.normalized();
            (toward + toward.perp() * INHALE_SWIRL) * (pull * (0.6 + 0.4 * charge) * (1.0 - gap.len() / reach * 0.7) * (gap.len() / 1.2).min(1.0) * dt)
        };
        for i in 0..self.players.len() {
            if i != idx && self.players[i].alive && !self.are_friends(idx, i) {
                let q = &mut self.players[i];
                q.shove(drag(q.pos, q.y) * q.body.mass);
            }
        }
        for m in self.primitives.iter_mut().filter(|m| m.active && m.captor == 0) {
            m.vel += drag(m.pos, m.y) * 2.2;
        }
        for k in self.pickups.iter_mut().filter(|k| k.captor == 0) {
            k.vel += drag(k.pos, k.y) * 2.2;
        }
        for o in self.obstacles.iter_mut().filter(|o| o.kind == ObstacleKind::Frustule) {
            o.vel += drag(o.pos, o.y);
        }
    }

    fn collapse(&mut self, idx: usize, power: f32) {
        let p = &mut self.players[idx];
        p.inhale = 0.0;
        p.vacuole_cooldown = VACUOLE_RELOAD;
        p.wear(OrganKind::Vacuole, 0.03);
        let (hole, y, peer) = (p.hole(), p.y, p.peer_id);
        let reach = COLLAPSE_REACH * p.body.scale.sqrt() * if p.mutated(Mutation::EventHorizon) { 1.3 } else { 1.0 };
        for i in 0..self.players.len() {
            let q = &self.players[i];
            if i == idx || !q.alive || (q.y - y).abs() > LAYER_REACH || !(q.body.contains(hole) || q.body.nearest_surface(hole).distance < reach) {
                continue;
            }
            let blow = Blow { attacker: idx, victim: i, origin: Origin::Wave, harm: Harm::Blast, force: 24.0 + 4.0 * power, at: hole };
            if let Verdict::Landed(_) | Verdict::Blocked(_) = self.deliver(blow) {
                let q = &mut self.players[i];
                q.stun = q.stun.max(COLLAPSE_STUN);
                q.shove(((hole - q.pos) * 1.5 - q.vel * 0.8) * q.body.mass);
            }
        }
        for i in 0..self.primitives.len() {
            let m = &mut self.primitives[i];
            if m.active && m.captor == 0 && m.species != PrimitiveSpecies::Photocyte && (m.y - y).abs() < LAYER_REACH && (m.pos - hole).len() < reach {
                m.active = false;
                let m = m.clone();
                self.rupture(&m, m.vel);
            }
        }
        self.wave(WaveKind::Collapse, hole, y, reach * 1.8);
        self.events.push(SimEvent::at(EVENT_COLLAPSE, hole, y, 1.0, peer as f32));
        if self.players[idx].wired(Synergy::Monsoon) {
            self.rain(idx, 1.0);
        }
    }

    pub(crate) fn blast(&mut self, idx: usize, charge: f32) {
        let p = &self.players[idx];
        let power = p.organ_power(OrganKind::Vacuole);
        let held = (0..p.organs.len()).any(|slot| p.organs[slot].kind == OrganKind::Vacuole && p.on_limb(slot));
        let (pos, y, peer, monsoon) = (if held { p.hole() } else { p.pos }, p.y, p.peer_id, p.wired(Synergy::Monsoon));
        let reach = (3.4 + 2.6 * charge) * if p.mutated(Mutation::EventHorizon) { 1.3 } else { 1.0 };
        let damage = (2.5 + 8.0 * charge) * (0.8 + 0.2 * power);
        for (i, _) in self.shockwave(Some(idx), pos, y, reach, damage, GUST * charge, Harm::Blast) {
            let q = &mut self.players[i];
            let away = (q.pos - pos).normalized();
            q.shove(away * (GUST * charge - q.vel.dot(away)).max(0.0) * q.body.mass);
        }
        self.repulse(peer, pos, y, reach, GUST * charge);
        self.wave(WaveKind::Blast, pos, y, reach);
        self.fluid.inject_vortex(pos, reach * 1.4, 0.0, -9.0 * charge);
        self.events.push(SimEvent::at(EVENT_BLAST, pos, y, charge, peer as f32));
        if monsoon {
            self.rain(idx, charge);
        }
    }

    fn repulse(&mut self, peer: i32, pos: Vec2, y: f32, reach: f32, push: f32) {
        let caught = |owner: i32, at: Vec2, h: f32| owner != peer && (h - y).abs() < LAYER_REACH && (at - pos).len() < reach;
        for d in self.darts.iter_mut().filter(|d| caught(d.owner_peer, d.pos, d.y)) {
            d.vel = (d.pos - pos).normalized() * d.vel.len();
            (d.owner_peer, d.ttl) = (peer, DART_LIFETIME);
        }
        for b in self.bombs.iter_mut().filter(|b| caught(b.owner_peer, b.pos, b.y)) {
            b.vel += (b.pos - pos).normalized() * push;
        }
    }

    fn rain(&mut self, idx: usize, charge: f32) {
        let (pos, level) = (self.players[idx].pos, self.players[idx].organ_power(OrganKind::Toxin));
        for k in 0..MONSOON_PUFFS {
            let out = Vec2::from_angle(k as f32 * core::f32::consts::TAU / MONSOON_PUFFS as f32);
            self.puff(idx, pos + out * 1.6, out * (7.0 + 5.0 * charge), level);
        }
    }

    pub(crate) fn shockwave(&mut self, source: Option<usize>, pos: Vec2, y: f32, reach: f32, damage: f32, push: f32, kind: Harm) -> Vec<(usize, Verdict)> {
        let mut struck = Vec::new();
        for i in 0..self.players.len() {
            let q = &self.players[i];
            if Some(i) == source || source.is_some_and(|s| self.are_friends(s, i)) {
                continue;
            }
            let Some(near) = q.nearness(pos, y, reach) else { continue };
            let force = damage * near;
            let away = (q.pos - pos).normalized() * (q.body.mass * push * near);
            match source {
                Some(attacker) => {
                    let verdict = self.deliver(Blow { attacker, victim: i, origin: Origin::Wave, harm: kind, force, at: pos });
                    if let Verdict::Landed(_) | Verdict::Blocked(_) = verdict {
                        self.players[i].shove(away);
                        struck.push((i, verdict));
                    }
                }
                None => {
                    self.players[i].endure(force, kind, pos);
                    self.players[i].shove(away);
                }
            }
        }
        for i in 0..self.primitives.len() {
            let m = &mut self.primitives[i];
            let gap = m.pos - pos;
            if !m.active || m.captor != 0 || (m.y - y).abs() > LAYER_REACH || gap.len() > reach {
                continue;
            }
            m.vel += gap.normalized() * push;
            m.stun = 0.5;
            m.hp -= damage;
            if m.hp <= 0.0 && m.species != PrimitiveSpecies::Photocyte {
                m.active = false;
                let m = m.clone();
                self.rupture(&m, m.vel);
            }
        }
        for k in self.pickups.iter_mut().filter(|k| k.captor == 0 && (k.y - y).abs() < LAYER_REACH && (k.pos - pos).len() < reach) {
            k.vel += (k.pos - pos).normalized() * push;
        }
        let mover = source.map_or(0, |s| self.players[s].peer_id);
        for i in 0..self.obstacles.len() {
            let o = &mut self.obstacles[i];
            if (o.y - y).abs() < LAYER_REACH && (o.pos - pos).len() < reach + o.radius {
                o.shove((o.pos - pos).normalized() * (push * 26.0), mover);
                self.chip(i, damage, pos);
            }
        }
        struck
    }

    pub(crate) fn try_shock(&mut self, idx: usize) {
        let p = &self.players[idx];
        if p.stun > 0.0 || p.cocoon_active {
            return;
        }
        for limb in 0..p.limbs.len() {
            self.spark_hand(idx, limb);
        }
        let p = &self.players[idx];
        let slots: Vec<usize> = (0..p.organs.len()).filter(|&i| p.organs[i].kind == OrganKind::Shock && !p.grounded(i) && !p.on_limb(i)).collect();
        let triggered = if p.input.free_move { p.input.inhale } else { p.input.shock };
        if !triggered || p.shock_cooldown > 0.0 || p.energy < SHOCK_ENERGY || slots.is_empty() {
            return;
        }
        let power: f32 = slots.iter().map(|&i| p.organs[i].power()).sum();
        let haste = p.coil_haste();
        let p = &mut self.players[idx];
        p.shock_cooldown = (2.4 - (power - 1.0) * 0.18).max(1.45) * haste;
        p.energy -= SHOCK_ENERGY;
        p.wear(OrganKind::Shock, 0.02);
        if self.ignite(idx, idx, power) {
            return;
        }
        self.discharge(Shock { shooter: idx, slots, origin: Origin::Bolt, damage: 9.0 + power * 1.6, power, range: coil_range(power), jolt: JOLT });
    }

    fn spark_hand(&mut self, idx: usize, limb: usize) {
        let p = &self.players[idx];
        let l = &p.limbs[limb];
        let Some(slot) = p.tool_on(l).filter(|&slot| p.organs[slot].kind == OrganKind::Shock) else { return };
        if !l.thrusting() || p.energy < HAND_COIL_ENERGY {
            return;
        }
        let power = p.organs[slot].power();
        let close = |(target, at): &(Target, Vec2)| (p.spark_tip(slot) - *at).len() < HAND_COIL_GAP + if let Target::Prey(i) = target { self.primitives[*i].radius } else { 0.0 };
        let caught = self.shock_targets(idx, p.spark_tip(slot)).iter().any(close);
        let haste = p.coil_haste();
        if !caught && !self.primed(idx) {
            return;
        }
        let p = &mut self.players[idx];
        p.energy -= HAND_COIL_ENERGY;
        p.wear(OrganKind::Shock, 0.02);
        (p.limbs[limb].punch, p.limbs[limb].reload) = (0.0, HAND_COIL_RELOAD * haste);
        if !self.ignite(idx, idx, power) {
            let origin = Origin::Hand(OrganKind::Shock);
            self.discharge(Shock { shooter: idx, slots: vec![slot], origin, damage: 20.0 + power * 5.0, power, range: HAND_COIL_GAP, jolt: HAND_JOLT });
        }
    }

    fn primed(&self, idx: usize) -> bool {
        let p = &self.players[idx];
        self.primed_at(p.pos, p.y, p.radius())
    }

    fn primed_at(&self, pos: Vec2, y: f32, girth: f32) -> bool {
        let near = |b: &&SporeBomb| (b.y - y).abs() < LAYER_REACH && (b.pos - pos).len() < girth + b.radius + STORM_SPARK;
        self.bombs.iter().filter(near).count() >= STORM_MIN_PUFFS
    }

    fn ignite(&mut self, idx: usize, spot: usize, power: f32) -> bool {
        let p = &self.players[spot];
        self.ignite_at(idx, p.pos, p.y, p.radius(), power)
    }

    fn ignite_at(&mut self, idx: usize, pos: Vec2, y: f32, girth: f32, power: f32) -> bool {
        if !self.primed_at(pos, y, girth) {
            return false;
        }
        let peer = self.players[idx].peer_id;
        let near = |b: &SporeBomb, reach: f32| (b.y - y).abs() < LAYER_REACH && (b.pos - pos).len() < reach;
        let gathered = self.bombs.iter().filter(|b| near(b, STORM_GATHER));
        let (fuel, sum) = gathered.fold((0.0, Vec2::ZERO), |(fuel, sum), b| (fuel + 1.0, sum + b.pos));
        let mut spared = 0.0;
        self.bombs.retain(|b| {
            if !near(b, STORM_GATHER) {
                return true;
            }
            spared += 1.0 - STORM_BURNS;
            let keep = spared >= 1.0;
            spared -= if keep { 1.0 } else { 0.0 };
            keep
        });
        let reach = storm_reach(fuel);
        let damage = (13.0 + fuel * 1.1).min(40.0) * (0.8 + 0.2 * power);
        for (i, verdict) in self.shockwave(Some(idx), pos, y, reach, damage, STORM_PUSH, Harm::Shock) {
            let q = &mut self.players[i];
            q.stun = q.stun.max(PARALYSIS);
            let end = q.pos;
            self.arc(idx, pos, end, y, 1.0, 1.0);
            if let Verdict::Landed(_) = verdict {
                self.finish(i);
            }
        }
        let singed = self.waves.iter().any(|w| w.kind == WaveKind::Storm && w.age * WAVE_SECONDS < STORM_AFTERGLOW);
        let author = &mut self.players[idx];
        if self.mode == GameMode::Duel
            && !singed
            && let Some(near) = author.nearness(pos, y, reach)
        {
            author.scorch(damage * near, STORM_PUSH * near, sum * (1.0 / fuel));
        }
        self.wave(WaveKind::Storm, pos, y, reach);
        self.events.push(SimEvent::at(EVENT_STORM, pos, y, fuel, peer as f32));
        true
    }

    fn discharge(&mut self, shock: Shock) {
        let shooter = shock.shooter;
        let me = &self.players[shooter];
        let y = me.y;
        let hand = (shock.origin != Origin::Bolt).then(|| me.spark_tip(shock.slots[0]));
        let gap = |target: Target, at: Vec2| match (hand, target) {
            (Some(tip), Target::Prey(i)) => (tip - at).len() - self.primitives[i].radius,
            (Some(tip), _) => (tip - at).len(),
            _ => me.body.nearest_surface(at).distance,
        };
        let mut targets: Vec<(Target, Vec2, f32)> = self
            .shock_targets(shooter, hand.unwrap_or(me.pos))
            .into_iter()
            .map(|(target, at)| (target, at, gap(target, at)))
            .filter(|(_, at, gap)| *gap < shock.range && !self.walled(me.pos, *at, y))
            .collect();
        targets.sort_by(|a, b| (matches!(a.0, Target::Prey(_)), a.2).partial_cmp(&(matches!(b.0, Target::Prey(_)), b.2)).unwrap());

        let coils: Vec<f32> = shock.slots.iter().map(|&slot| me.organs[slot].angle_offset).collect();
        let chained = self.players[shooter].mutated(Mutation::ChainLightning);
        for k in 0..coils.len() {
            let Some(&(target, at, _)) = targets.get(k) else {
                if targets.is_empty() {
                    let body = &self.players[shooter].body;
                    let tip = body.coil_tip(coils[k]);
                    let end = tip + rotate(body.mount_dir(coils[k]), self.rng.range(-0.5, 0.5)) * 1.3;
                    self.arc(shooter, tip, end, y, 0.5, 0.0);
                }
                continue;
            };
            let from = hand.unwrap_or_else(|| self.players[shooter].body.spark_gap(&coils, at));
            let mut end = self.electrocute(&shock, target, from, shock.damage);
            let mut struck = vec![target];
            for _ in 0..if chained { CHAIN_JUMPS } else { 0 } {
                let next = self.shock_targets(shooter, end).into_iter().filter(|(t, at)| !struck.contains(t) && (*at - end).len() < CHAIN_RANGE);
                let Some((next, _)) = next.min_by(|a, b| (a.1 - end).len_sq().total_cmp(&(b.1 - end).len_sq())) else { break };
                struck.push(next);
                end = self.electrocute(&shock, next, end, shock.damage * 0.75);
            }
        }
    }

    fn shock_targets(&self, shooter: usize, from: Vec2) -> Vec<(Target, Vec2)> {
        let (peer, y) = (self.players[shooter].peer_id, self.players[shooter].y);
        let rivals = (0..self.players.len())
            .filter(|&i| i != shooter && self.players[i].alive && (self.players[i].y - y).abs() <= LAYER_REACH)
            .filter(|&i| !self.are_friends(shooter, i))
            .map(|i| (Target::Cell(i), self.players[i].body.nearest_surface(from).point));
        let prey = self
            .primitives
            .iter()
            .enumerate()
            .filter(|(_, m)| m.active && m.captor == 0 && m.species != PrimitiveSpecies::Photocyte && (m.y - y).abs() <= LAYER_REACH)
            .filter(|(_, m)| m.species != PrimitiveSpecies::PlayerClone || m.owner_peer != peer)
            .map(|(i, m)| (Target::Prey(i), m.pos));
        rivals.chain(prey).collect()
    }

    fn electrocute(&mut self, shock: &Shock, target: Target, from: Vec2, damage: f32) -> Vec2 {
        let shooter = shock.shooter;
        match target {
            Target::Cell(i) => {
                let p = &self.players[i];
                let (at, depth) = (p.body.nearest_surface(from).point, p.y);
                let grip = match self.deliver(Blow { attacker: shooter, victim: i, origin: shock.origin, harm: Harm::Shock, force: damage, at }) {
                    Verdict::Landed(_) => 1.0,
                    Verdict::Blocked(_) => 0.45,
                    Verdict::Ignored | Verdict::Parried => 0.0,
                };
                let p = &mut self.players[i];
                p.stun = p.stun.max(shock.jolt * grip);
                self.arc(shooter, from, at, depth, 0.4 + 0.6 * grip, 1.0);
                self.ignite(shooter, i, shock.power);
                at
            }
            Target::Prey(i) => {
                let m = &mut self.primitives[i];
                m.hp -= damage;
                m.stun = PARALYSIS * 1.6;
                m.active = m.hp > 0.0;
                let m = m.clone();
                if !m.active {
                    self.rupture(&m, m.vel);
                }
                self.arc(shooter, from, m.pos, m.y, 0.9, 0.5);
                self.ignite_at(shooter, m.pos, m.y, m.radius, shock.power);
                m.pos
            }
        }
    }

    fn arc(&mut self, shooter: usize, from: Vec2, to: Vec2, to_y: f32, intensity: f32, weight: f32) {
        let p = &self.players[shooter];
        let arc = ElectricArc { from: [from.x, p.y, from.y], to: [to.x, to_y, to.y], drift: p.vel, intensity, ttl: 0.24 };
        self.arcs.push(arc);
        self.events.push(SimEvent::at(EVENT_SHOCK_ARC, to, to_y, p.peer_id as f32, weight));
    }

    pub(crate) fn step_live_shells(&mut self) {
        for idx in self.turns() {
            if !self.players[idx].alive || !self.players[idx].wired(Synergy::LiveShell) {
                continue;
            }
            for i in 0..self.players.len() {
                if i == idx || !self.players[i].alive || (self.players[i].y - self.players[idx].y).abs() > LAYER_REACH || self.are_friends(idx, i) {
                    continue;
                }
                let (shell, other) = (&self.players[idx].body, &self.players[i].body);
                if (shell.com - other.com).len() > shell.reach() + other.reach() {
                    continue;
                }
                let blades = (0..other.rods.len()).map(|r| crate::body::span(other, &other.rods[r]).1);
                let touching = other
                    .nodes
                    .iter()
                    .map(|n| n.pos)
                    .chain(blades)
                    .map(|p| shell.nearest_surface(p))
                    .filter(|s| shell.armored[s.edge] && s.distance < ZAP_GAP * shell.scale)
                    .min_by(|a, b| a.distance.total_cmp(&b.distance));
                if let Some(spot) = touching {
                    self.zap(idx, i, spot.point);
                }
            }
        }
    }

    pub(crate) fn zap(&mut self, shell: usize, toucher: usize, at: Vec2) {
        let p = &self.players[shell];
        if p.energy < ZAP_ENERGY {
            return;
        }
        let power: f32 = (0..p.organs.len()).filter(|&i| p.grounded(i)).map(|i| p.organs[i].power()).sum();
        let force = (8.0 + power * 3.8) * (STATIC_AT_REST + STATIC_PER_SPEED * p.vel.len());
        let v = &self.players[toucher];
        let (to, y) = (v.body.nearest_surface(at).point, v.y);
        let verdict = self.deliver(Blow { attacker: shell, victim: toucher, origin: Origin::Shell, harm: Harm::Shock, force, at: to });
        if verdict == Verdict::Ignored {
            return;
        }
        let p = &mut self.players[shell];
        p.energy -= ZAP_ENERGY;
        p.wear(OrganKind::Shock, 0.02);
        let v = &mut self.players[toucher];
        v.stun = v.stun.max(if let Verdict::Landed(_) = verdict { 0.28 } else { 0.13 });
        self.arc(shell, at, to, y, 0.8, 0.6);
    }

    pub(crate) fn try_darts(&mut self, idx: usize) {
        let p = &mut self.players[idx];
        let barrels: Vec<usize> = (0..p.organs.len()).filter(|&slot| p.organs[slot].kind == OrganKind::Needler).collect();
        let triggered = if p.input.free_move { p.input.chirp } else { p.input.shock };
        if !triggered || p.dart_cooldown > 0.0 || p.stun > 0.0 || barrels.is_empty() {
            return;
        }
        let next = (p.barrel + 1) % barrels.len();
        let slot = barrels[next];
        let punch = p.organs[slot].power();
        let payload = p.capsule(slot);
        let effort = DART_ENERGY * (0.65 + 0.35 * punch) + if payload.is_some() { CAPSULE_ENERGY } else { 0.0 };
        if p.energy < effort {
            return;
        }
        p.dart_cooldown = DART_RELOAD / (barrels.len() as f32).powf(BARREL_HASTE);
        p.energy -= effort;
        p.barrel = next;
        let aim = Vec2::new(p.input.aim_x, p.input.aim_z);
        let spread: &[f32] = if p.mutated(Mutation::Volley) { &[-0.13, 0.0, 0.13] } else { &[0.0] };
        let (charged, homing) = (p.wired(Synergy::Railgun), p.wired(Synergy::HunterEye));
        let mut launched = Vec::new();
        let socket = p.socket(slot);
        let muzzle = socket.at + socket.out * (0.5 * p.body.scale);
        let play = if p.on_limb(slot) { HELD_SWIVEL } else { DART_SWIVEL };
        let swivel = wrap_angle((aim - muzzle).angle() - socket.out.angle()).clamp(-play, play);
        p.recoil(muzzle, rotate(socket.out, swivel));
        for s in spread {
            let along = rotate(socket.out, swivel + s);
            launched.push(Dart {
                owner_peer: p.peer_id,
                pos: muzzle,
                y: p.y,
                vel: along * (DART_SPEED + socket.vel.dot(along) * 0.5),
                ttl: DART_LIFETIME,
                damage: (6.2 + punch * 4.2) / (1.0 + 0.32 * (spread.len() - 1) as f32) * if charged { RAILGUN_SHARE } else { 1.0 },
                charged,
                homing,
                payload,
            });
        }
        p.organs[slot].wear(0.008);
        for d in &launched {
            self.events.push(SimEvent::at(EVENT_DART, d.pos, d.y, d.vel.angle(), d.owner_peer as f32));
        }
        self.darts.append(&mut launched);
    }

    pub(crate) fn step_darts(&mut self, dt: f32) {
        let mut darts = core::mem::take(&mut self.darts);
        darts.retain_mut(|d| {
            d.ttl -= dt;
            d.ttl > 0.0 && self.fly(d, dt)
        });
        self.darts.append(&mut darts);
    }

    fn pop(&mut self, payload: Payload, owner: usize, at: Vec2, y: f32, share: f32) {
        match payload {
            Payload::Toxin => {
                for k in 0..CAPSULE_PUFFS {
                    let out = Vec2::from_angle(k as f32 * core::f32::consts::TAU / CAPSULE_PUFFS as f32);
                    self.puff(owner, at, out * CAPSULE_SPRAY, CAPSULE_GLAND);
                    let puff = self.bombs.last_mut().unwrap();
                    (puff.y, puff.damage) = (y, puff.damage * share);
                }
                self.events.push(SimEvent::at(EVENT_ACID_BURST, at, y, share, self.players[owner].peer_id as f32));
            }
            Payload::Shock => {
                for (i, _) in self.shockwave(Some(owner), at, y, CAPSULE_SPARK_REACH, CAPSULE_SPARK, 0.0, Harm::Shock) {
                    let q = &mut self.players[i];
                    q.stun = q.stun.max(CAPSULE_STUN * share);
                }
                let sting = at + Vec2::from_angle(self.rng.range(0.0, core::f32::consts::TAU)) * CAPSULE_SPARK_REACH;
                self.arcs.push(ElectricArc { from: [at.x, y, at.y], to: [sting.x, y, sting.y], drift: Vec2::ZERO, intensity: share, ttl: 0.24 });
                self.events.push(SimEvent::at(EVENT_SHOCK_ARC, at, y, self.players[owner].peer_id as f32, 0.5));
                self.ignite_at(owner, at, y, 0.0, CAPSULE_GLAND);
            }
            Payload::Vacuole => {
                self.shockwave(Some(owner), at, y, CAPSULE_PULL_REACH, CAPSULE_CRUSH, -CAPSULE_PULL * share, Harm::Blast);
                self.fluid.inject_vortex(at, CAPSULE_PULL_REACH, 0.0, CAPSULE_PULL * share);
                self.wave(WaveKind::Collapse, at, y, CAPSULE_PULL_REACH);
            }
        }
    }

    fn fly(&mut self, d: &mut Dart, dt: f32) -> bool {
        let owner = self.players.iter().position(|p| p.peer_id == d.owner_peer);
        if let (true, Some(owner)) = (d.homing, owner) {
            let ahead = d.vel.normalized();
            let rivals = (0..self.players.len()).filter(|&i| i != owner && self.players[i].alive && !self.are_friends(owner, i));
            let seen = rivals.map(|i| &self.players[i]).filter(|p| (p.y - d.y).abs() < LAYER_REACH && (p.pos - d.pos).normalized().dot(ahead) > 0.75);
            if let Some(prey) = seen.min_by(|a, b| (a.pos - d.pos).len_sq().total_cmp(&(b.pos - d.pos).len_sq())) {
                let turn = wrap_angle((prey.pos - d.pos).angle() - d.vel.angle()).clamp(-HOMING * dt, HOMING * dt);
                d.vel = rotate(d.vel, turn);
            }
        }
        let from = d.pos;
        let to = from + d.vel * dt;
        let tip = to + d.vel.normalized() * DART_LENGTH;
        for i in 0..self.obstacles.len() {
            let o = &self.obstacles[i];
            if o.solid() && (o.y - d.y).abs() < LAYER_REACH && segment_hits_disc(from, tip, o.pos, o.radius) {
                self.events.push(SimEvent::at(EVENT_DEFLECT, tip, d.y, 0.4, 0.0));
                let shell = o.pos + (from - o.pos).normalized() * o.radius;
                self.chip(i, d.damage, from);
                if let (Some(payload), Some(owner)) = (d.payload, owner) {
                    self.pop(payload, owner, shell, d.y, 1.0);
                }
                return false;
            }
        }
        for i in 0..self.players.len() {
            let v = &self.players[i];
            if !v.alive || v.peer_id == d.owner_peer || (v.y - d.y).abs() > LAYER_REACH || (v.pos - to).len() > v.body.reach() + 1.0 {
                continue;
            }
            if owner.is_some_and(|o| self.are_friends(o, i)) {
                continue;
            }
            let arm = v.limbs.iter().position(|l| {
                let curve = l.curve(&v.body);
                (2..TAIL_POINTS).any(|k| segment_hits_disc(from, tip, curve[k], l.thickness(k) * v.body.scale))
            });
            if let (Some(arm), Some(owner)) = (arm, owner) {
                let share = if v.limbs[arm].plated { CAPSULE_BLOCKED } else { 1.0 };
                self.wound_limb(i, arm, owner, d.bite());
                if let Some(payload) = d.payload {
                    self.pop(payload, owner, tip, d.y, share);
                }
                return false;
            }
            let Some(entry) = v.body.entry(from, tip) else { continue };
            let mount = entry.mount();
            let plated = v.find_covering_organ(mount, true, false).is_some();
            let parried = v.deflects(d.pos);
            let Some(owner) = owner else { return false };
            let share = if plated && !d.charged { 0.6 } else { 1.0 };
            let blow = Blow { attacker: owner, victim: i, origin: Origin::Dart, harm: Harm::Dart, force: d.bite() * share, at: entry.point };
            let verdict = if parried { Verdict::Parried } else { self.deliver(blow) };
            if let Verdict::Landed(_) | Verdict::Blocked(_) = verdict
                && let Some(payload) = d.payload.take()
            {
                self.pop(payload, owner, entry.point, d.y, if plated && !d.charged { CAPSULE_BLOCKED } else { 1.0 });
            }
            if parried || plated && !d.charged {
                let along = d.vel.dot(entry.normal);
                let v = &mut self.players[i];
                d.vel = if parried { Vec2::from_angle(v.return_angle(entry.point)) * (d.vel.len() * 1.2) } else { (d.vel - entry.normal * (2.0 * along)) * 0.75 };
                d.pos = entry.point + d.vel.normalized() * 0.3;
                d.owner_peer = v.peer_id;
                d.ttl = d.ttl.max(DART_LIFETIME * 0.7);
                d.damage *= if parried { 1.5 } else { 1.0 };
                self.events.push(SimEvent::at(EVENT_DEFLECT, entry.point, d.y, 1.0, v.peer_id as f32));
                if parried {
                    v.reward_parry();
                }
                return true;
            }
            if let Verdict::Landed(dealt) | Verdict::Blocked(dealt) = verdict {
                let v = &mut self.players[i];
                v.snare();
                if d.charged {
                    v.stun = v.stun.max(0.16);
                }
                let out = v.body.mount_dir(mount).angle();
                self.events.push(SimEvent::at(EVENT_PIERCE, entry.point, d.y, dealt * 0.7, out));
            }
            return false;
        }
        for i in 0..self.primitives.len() {
            let m = &mut self.primitives[i];
            if m.active && m.captor == 0 && (m.y - d.y).abs() < LAYER_REACH && segment_hits_disc(from, tip, m.pos, m.radius * 0.8) {
                m.hp -= d.damage;
                m.vel += d.vel * 0.12;
                m.stun = 0.4;
                m.active = m.hp > 0.0;
                let m = m.clone();
                if !m.active {
                    self.rupture(&m, d.vel * 0.15);
                }
                if let (Some(payload), Some(owner)) = (d.payload, owner) {
                    self.pop(payload, owner, tip, d.y, 1.0);
                }
                return false;
            }
        }
        d.pos = to;
        d.pos.len() < self.arena_radius
    }

    pub(crate) fn step_waves(&mut self, dt: f32) {
        self.waves.iter_mut().for_each(|w| w.age += dt / WAVE_SECONDS);
        self.waves.retain(|w| w.age < 1.0);
    }

    fn walled(&self, from: Vec2, to: Vec2, y: f32) -> bool {
        self.obstacles.iter().any(|o| o.solid() && (o.y - y).abs() < LAYER_REACH && segment_hits_disc(from, to, o.pos, o.radius * 0.92))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use OrganKind::*;

    const DT: f32 = 1.0 / 60.0;

    fn range(organs: [&[(OrganKind, f32)]; 2]) -> WorldSim {
        let mut sim = WorldSim::new(3, GameMode::Ffa);
        sim.obstacles.clear();
        sim.primitives.iter_mut().for_each(|m| m.active = false);
        for (i, organs) in organs.into_iter().enumerate() {
            sim.add_player(i as i32 + 1, false, i as u8);
            let p = &mut sim.players[i];
            p.organs = organs.iter().map(|&(kind, at)| OrganSlot::new(kind, 1, at)).collect();
            (p.pos, p.heading, p.y, p.grace) = (Vec2::new(8.0 * i as f32, 0.0), 0.0, 0.0, 0.0);
            p.recompute_derived();
            p.regrow_body();
            (p.hp, p.energy) = (p.max_hp, p.max_energy);
        }
        sim
    }

    fn shoot(sim: &mut WorldSim, payload: Option<Payload>) {
        sim.darts.push(Dart { owner_peer: 1, pos: Vec2::new(3.0, 0.0), y: 0.0, vel: Vec2::new(DART_SPEED, 0.0), ttl: 0.5, damage: 10.0, charged: false, homing: false, payload });
        for _ in 0..30 {
            sim.step_darts(DT);
        }
    }

    fn hurt(sim: &WorldSim, i: usize) -> f32 {
        sim.players[i].max_hp - sim.players[i].hp
    }

    #[test]
    fn a_needle_is_loaded_only_by_the_nearest_gland_within_reach_and_costs_more() {
        let fired = |organs: &[(OrganKind, f32)]| {
            let mut sim = range([organs, &[]]);
            sim.players[0].input = PlayerInput { shock: true, aim_x: 9.0, ..Default::default() };
            let rested = sim.players[0].energy;
            sim.try_darts(0);
            (sim.darts[0].payload, rested - sim.players[0].energy)
        };
        let (plain, base) = fired(&[(Needler, 0.0), (Toxin, 1.0)]);
        assert_eq!(plain, None);
        for (organs, expected) in [
            (&[(Needler, 0.0), (Toxin, 0.8)][..], Payload::Toxin),
            (&[(Needler, 0.0), (Toxin, 0.8), (Vacuole, -0.5)][..], Payload::Vacuole),
            (&[(Limb, 0.0), (Needler, 0.0), (Shock, 0.1)][..], Payload::Shock),
        ] {
            let (payload, spent) = fired(organs);
            assert_eq!(payload, Some(expected));
            assert!((spent - base - CAPSULE_ENERGY).abs() < 1e-3, "{base} {spent}");
        }
    }

    #[test]
    fn every_capsule_adds_its_own_effect_to_the_wound() {
        let hit = |payload, hide: &[(OrganKind, f32)]| {
            let mut sim = range([&[], hide]);
            shoot(&mut sim, payload);
            sim
        };
        for hide in [&[][..], &[(Armor, core::f32::consts::PI)][..]] {
            let blocked = !hide.is_empty();
            let plain = hit(None, hide);
            let toxin = hit(Some(Payload::Toxin), hide);
            let shock = hit(Some(Payload::Shock), hide);
            let hole = hit(Some(Payload::Vacuole), hide);
            let (jolt, pull) = (hurt(&shock, 1) - hurt(&plain, 1), hole.players[1].vel.x - plain.players[1].vel.x);
            println!("blocked {blocked}: puffs {} x {:.2}, jolt {jolt:.2} hp, stun {:.3}, pull {pull:.2}, implosion {:.2} hp", toxin.bombs.len(), toxin.bombs[0].damage, shock.players[1].stun, hurt(&hole, 1) - hurt(&plain, 1));
            assert_eq!((toxin.bombs.len(), plain.bombs.len()), (CAPSULE_PUFFS, 0));
            assert!(if blocked { jolt < 4.0 } else { (6.0..9.0).contains(&jolt) }, "{jolt}");
            assert_eq!(shock.players[1].stun, CAPSULE_STUN * if blocked { CAPSULE_BLOCKED } else { 1.0 });
            assert!(pull < -2.0, "{pull}");
        }
        let dose = |hide| hit(Some(Payload::Toxin), hide).bombs[0].damage;
        assert_eq!(dose(&[(Armor, core::f32::consts::PI)]), dose(&[]) * CAPSULE_BLOCKED);
    }

    #[test]
    fn a_parried_capsule_comes_back_loaded() {
        let mut sim = range([&[], &[(Reflexor, core::f32::consts::PI)]]);
        let me = sim.players[0].pos;
        let q = &mut sim.players[1];
        (q.parry, q.was_parrying, q.input.aim_x, q.input.aim_z) = (1.0, true, me.x, me.y);
        shoot(&mut sim, Some(Payload::Shock));
        println!("returned: shooter lost {:.2}, stun {:.2}; parrier lost {:.2}", hurt(&sim, 0), sim.players[0].stun, hurt(&sim, 1));
        assert!(sim.players[0].stun == CAPSULE_STUN && hurt(&sim, 0) > 15.0 && hurt(&sim, 1) == 0.0);
        assert!(sim.players[1].parry_hit && sim.players[1].parry == 0.0);
        sim.try_parry(1);
        assert_eq!(sim.players[1].recovery, 0.0);
    }

    #[test]
    fn a_rock_pops_the_capsule_on_its_near_side() {
        let mut sim = range([&[], &[]]);
        sim.players[1].pos.x = 30.0;
        sim.obstacles.push(crate::terrain::Obstacle::new(ObstacleKind::Grain, Vec2::new(9.0, 0.0), 0.0, 2.5, 0.0));
        shoot(&mut sim, Some(Payload::Toxin));
        assert_eq!(sim.bombs.len(), CAPSULE_PUFFS);
        assert!(sim.bombs.iter().all(|b| (b.pos.x - 6.5).abs() < 0.01 && b.owner_peer == 1), "{:?}", sim.bombs);
    }

    #[test]
    fn a_spark_lights_a_cloud_nobody_nearby_owns() {
        for owner in [0, 1] {
            let mut sim = range([&[], &[]]);
            for k in 0..STORM_MIN_PUFFS {
                sim.puff(owner, Vec2::new(6.0, k as f32 * 0.1), Vec2::ZERO, 1.0);
            }
            shoot(&mut sim, Some(Payload::Shock));
            println!("cloud of {owner}: storm took {:.2}, {} puffs left", hurt(&sim, 1), sim.bombs.len());
            assert!(sim.events.iter().any(|e| e.kind == EVENT_STORM));
        }
    }

    #[test]
    fn a_starter_cell_parries_a_frontal_lunge_with_its_bare_nose() {
        const STARTER: &[(OrganKind, f32)] = &[(Spike, 0.0), (Flagellum, core::f32::consts::PI)];
        let duel = |press_at: f32, facing: f32, lancer: &[(OrganKind, f32)]| {
            let mut sim = range([STARTER, lancer]);
            for (i, at, heading) in [(0, Vec2::ZERO, facing), (1, Vec2::new(6.0, 0.6), core::f32::consts::PI)] {
                let p = &mut sim.players[i];
                (p.pos, p.heading) = (at, heading);
                p.regrow_body();
            }
            let gap = |sim: &WorldSim| (sim.players[1].pos - sim.players[0].pos).len();
            let (mut caught, mut stun, mut closest) = (false, 0.0_f32, f32::MAX);
            for tick in 0..75 {
                let parry = sim.players[1].lunge > 0.0 && gap(&sim) < press_at;
                sim.set_player_input(1, PlayerInput { parry, ..Default::default() });
                sim.set_player_input(2, PlayerInput { jet: tick < 20, move_z: if caught { 0.0 } else { -1.0 }, ..Default::default() });
                sim.step(DT);
                if sim.events.drain(..).any(|e| e.kind == EVENT_PARRY) {
                    caught = true;
                    assert!(sim.players[0].parry_hit && sim.players[0].parry == 0.0);
                }
                assert_eq!(sim.players[0].recovery, 0.0);
                stun = stun.max(sim.players[1].stun);
                closest = closest.min(gap(&sim));
            }
            println!("press at {press_at} facing {facing:.2}: caught {caught}, lost {:.2}, attacker stun {stun:.2} lost {:.2}, gap {closest:.2} -> {:.2}", hurt(&sim, 0), hurt(&sim, 1), gap(&sim));
            (caught, stun, gap(&sim) - closest, sim)
        };
        let (caught, stun, thrown, sim) = duel(4.5, 0.0, STARTER);
        assert!(caught && hurt(&sim, 0) == 0.0, "caught {caught}, lost {}", hurt(&sim, 0));
        assert!((stun - BARE_PARRY_STUN).abs() < 1.5 * DT && thrown > 1.0, "stunned {stun}, thrown {thrown}");
        assert!(sim.players[0].riposte > 0.0 && sim.players[0].ledger.parries == 1);
        assert!(duel(4.5, 0.0, &[(Flagellum, core::f32::consts::PI)]).0, "a blunt lunge must be caught too");
        let (caught, _, _, sim) = duel(0.0, 0.0, STARTER);
        assert!(!caught && hurt(&sim, 0) > 4.0, "the same lunge must land when nobody parries: {}", hurt(&sim, 0));
        let (caught, _, _, sim) = duel(4.5, core::f32::consts::PI, STARTER);
        assert!(!caught && hurt(&sim, 0) > 0.0 && sim.players[0].parry_cooldown > 0.0, "a turned back guards nothing");
    }

    #[test]
    fn a_bare_parry_costs_energy_and_drops_the_coil() {
        let mut sim = range([&[(Spike, 0.0)], &[]]);
        let p = &mut sim.players[0];
        (p.lunge, p.input.parry) = (-0.5, true);
        sim.try_parry(0);
        let p = &sim.players[0];
        assert_eq!((p.lunge, p.parry, p.parry_cooldown, p.max_energy - p.energy), (0.0, BARE_PARRY_WINDOW, BARE_PARRY_RELOAD, PARRY_ENERGY));
    }

    #[test]
    fn an_empty_parry_costs_only_its_cooldown() {
        for (guard, reload) in [(&[][..], BARE_PARRY_RELOAD), (&[(Reflexor, 0.0)][..], PARRY_RELOAD)] {
            let mut sim = range([guard, &[]]);
            sim.players[0].input.parry = true;
            sim.try_parry(0);
            let p = &sim.players[0];
            assert!(p.was_parrying && p.parry > 0.0 && p.parry_cooldown == reload);
            while sim.players[0].was_parrying {
                sim.players[0].tick_timers(DT);
                sim.try_parry(0);
            }
            assert!(sim.players[0].parry_cooldown > 0.0 && sim.players[0].recovery == 0.0);
            while sim.players[0].parry_cooldown > 0.0 {
                sim.try_parry(0);
                assert_eq!(sim.players[0].parry, 0.0, "a reloading guard must not parry");
                sim.players[0].tick_timers(DT);
            }
            sim.players[0].recovery = 1.0;
            sim.try_parry(0);
            assert!(sim.players[0].parry > 0.0, "a ready guard must answer at once, even while recovering");
        }
    }

    #[test]
    fn a_parry_kills_the_burst_and_throws_the_attacker_back() {
        for guard in [&[][..], &[(Reflexor, 0.0)][..]] {
            let thrown = [6.4, 18.5, 30.0].map(|speed| {
                let mut sim = range([guard, &[(Spike, 0.0)]]);
                let a = &mut sim.players[1];
                a.shove(Vec2::new(-speed * a.body.mass, 0.0));
                (a.lunge, a.dash_timer, a.burst_speed, a.charge) = (0.28, 0.16, speed, 1.0);
                sim.repel(0, 1, Vec2::new(1.0, 0.0), speed);
                let a = &sim.players[1];
                println!("guard {guard:?}: {speed} u/s in, {:.2} u/s out", a.vel.x);
                assert_eq!((a.lunge, a.dash_timer, a.burst_speed, a.charge, a.lunge_cooldown), (0.0, 0.0, 0.0, 0.0, BURST_LOCKOUT));
                assert!(a.was_charging, "a held button must not wind up again after the stun");
                a.vel.x
            });
            assert!(thrown[0] > PARRY_SHOVE && thrown.is_sorted(), "a harder lunge must bounce harder: {thrown:?}");
        }
    }

    fn dueling(organs: [&[(OrganKind, f32)]; 2]) -> WorldSim {
        let mut sim = range(organs);
        sim.mode = GameMode::Duel;
        sim.banish_wilds();
        sim
    }

    #[test]
    fn free_move_needler_fires_on_chirp_and_recoil_surfs_faster_than_swimming() {
        const GUNNER: &[(OrganKind, f32)] = &[(Needler, 0.0), (Flagellum, core::f32::consts::PI)];
        let ride = |heading: f32, trigger: PlayerInput| {
            let mut sim = dueling([GUNNER, &[]]);
            sim.players[1].pos = Vec2::new(0.0, 18.0);
            sim.players[1].regrow_body();
            sim.players[0].heading = heading;
            sim.players[0].regrow_body();
            let (mut top, mut shots) = (0.0_f32, 0);
            for _ in 0..60 {
                let aim = sim.players[0].pos + Vec2::from_angle(heading) * 9.0;
                sim.set_player_input(1, PlayerInput { aim_x: aim.x, aim_z: aim.y, move_x: -1.0, free_move: true, ..trigger });
                sim.step(DT);
                shots += sim.events.drain(..).filter(|e| e.kind == EVENT_DART).count();
                top = top.max(-sim.players[0].vel.x);
            }
            (top, -sim.players[0].pos.x, shots)
        };
        let (swim, swum, none) = ride(core::f32::consts::PI, PlayerInput::default());
        let (surf, surfed, shots) = ride(0.0, PlayerInput { chirp: true, ..Default::default() });
        println!("swimming {swim:.2} u/s, {swum:.2} u in 1 s; surfing {surf:.2} u/s, {surfed:.2} u with {shots} shots; ratio {:.2}", surf / swim);
        assert_eq!(none, 0);
        assert!(shots >= 2 && surf > swim * 1.25 && surf <= SURF_TOP_SPEED + 0.5 && surfed > swum, "{surf} {swim}");
        assert_eq!(ride(0.0, PlayerInput { shock: true, ..Default::default() }).2, 0, "the lunge button must not fire the needler");

        let kick = |free_move: bool, facing: f32| {
            let mut sim = dueling([GUNNER, &[]]);
            sim.players[0].input = PlayerInput { free_move, chirp: free_move, shock: !free_move, aim_x: 9.0 * facing.cos(), aim_z: 9.0 * facing.sin(), ..Default::default() };
            sim.try_darts(0);
            (sim.players[0].vel.len(), sim.players[0].ang_vel, SURF_KICK * sim.players[0].vigor())
        };
        let ((legacy, _, _), (still, _, promised), (_, spin, _)) = (kick(false, 0.0), kick(true, 0.0), kick(true, 0.6));
        println!("one shot from rest: legacy {legacy:.2} u/s, free {still:.2} u/s; aimed 0.6 rad aside it spins {spin:.2} rad/s");
        assert!((still - promised).abs() < 1e-3 && legacy < 3.0 && spin.abs() < 1e-3, "{still} {promised} {legacy} {spin}");
    }

    #[test]
    fn free_move_shock_fires_on_inhale_and_ignites_acid_even_on_author() {
        let storm = |mode: GameMode, puffs: usize, beside: f32, coils: usize, input: PlayerInput| {
            let coils: Vec<(OrganKind, f32)> = (0..coils).map(|k| (Shock, k as f32 * 0.5)).collect();
            let mut sim = dueling([&coils, &[]]);
            sim.mode = mode;
            sim.players[1].pos = Vec2::new(4.5, 0.0);
            sim.players[1].regrow_body();
            for k in 0..puffs {
                sim.puff(0, Vec2::new(beside, (k % 8) as f32 * 0.1 - 0.35), Vec2::ZERO, 1.0);
            }
            sim.players[0].input = PlayerInput { aim_x: 9.0, free_move: true, ..input };
            sim.try_shock(0);
            let storms = sim.events.iter().filter(|e| e.kind == EVENT_STORM).count();
            let lost = [0, 1].map(|i| hurt(&sim, i) / sim.players[i].max_hp);
            println!("{mode:?}, {} coils, {puffs} puffs at {beside}: {storms} storms, author lost {:.1}%, rival {:.1}%, author thrown {:.2} u/s", coils.len(), lost[0] * 100.0, lost[1] * 100.0, sim.players[0].vel.x);
            (storms, lost, sim.players[0].vel.x)
        };
        let inhale = PlayerInput { inhale: true, ..Default::default() };
        assert_eq!(storm(GameMode::Duel, 20, 1.5, 1, PlayerInput { shock: true, ..Default::default() }), (0, [0.0; 2], 0.0), "the lunge button must not spark the coil");
        let (storms, lost, thrown) = storm(GameMode::Duel, 20, 1.5, 1, inhale);
        assert!(storms == 1 && lost.iter().all(|share| (0.1..0.36).contains(share)) && thrown < -3.0, "{lost:?} {thrown}");
        let (storms, lost, thrown) = storm(GameMode::Ffa, 20, 1.5, 1, inhale);
        assert!(storms == 1 && lost[0] == 0.0 && lost[1] > 0.1 && thrown == 0.0, "outside a duel the author stays immune");
        for coils in [1, 3] {
            for beside in [1.5, 5.0] {
                let (storms, lost, _) = storm(GameMode::Duel, 60, beside, coils, inhale);
                assert!(storms > 0 && lost.iter().all(|share| *share > 0.0 && *share < 0.36), "{coils} coils: {lost:?}");
            }
        }
        let mut volley = dueling([&[], &[]]);
        (0..60).for_each(|k| volley.puff(0, Vec2::new(4.0, (k % 8) as f32 * 0.1 - 0.35), Vec2::ZERO, 1.0));
        (0..3).for_each(|_| volley.pop(Payload::Shock, 0, Vec2::new(4.0, 0.0), 0.0, 1.0));
        let (storms, lost) = (volley.waves.iter().filter(|w| w.kind == WaveKind::Storm).count(), hurt(&volley, 0) / volley.players[0].max_hp);
        println!("a volley of three capsules: {storms} storms, author lost {:.1}%", lost * 100.0);
        assert!(storms > 1 && (0.1..0.36).contains(&lost), "{storms} storms took {lost}");
    }
}
