use crate::body::{rotate, segment_hits_disc, SoftBody, StrikeKind, Strike, TAIL_POINTS};
use crate::combat::{Harm, LAYER_REACH};
use crate::genome::{carrier, Mutation};
use crate::types::*;
use crate::world::*;

const REACH: f32 = 2.7;
const REACH_PER_LEVEL: f32 = 0.30;
const ELASTIC: f32 = 1.35;
const LONG_ARM: f32 = 1.45;
pub(crate) const SWIVEL: f32 = 1.15;
const CLEARANCE: f32 = 0.16;
const SHORTEST: f32 = 0.5;
const JOINT_CLEARANCE: f32 = 0.02;
const TURN_SPEED: f32 = 3.4;
const GUARD_REACH: f32 = 0.55;
const STIFFNESS: f32 = 110.0;
const THRUST_STIFFNESS: f32 = 620.0;
const DAMPING: f32 = 15.0;
const TOP_SPEED: f32 = 30.0;
const TOOL_INERTIA: f32 = 2.0;
const TOOL_REACH: f32 = 0.75;
const WINDUP: f32 = 0.19;
const THRUST: f32 = 0.22;
const STAB_ENERGY: f32 = 8.0;
const FEINT_REFUND: f32 = 0.7;
const FEINT_RELOAD: f32 = 0.12;
const WIND_FADE: f32 = 1.5;
const SWEEP_PACE: f32 = 0.3;
const CLASH_SPEED: f32 = 3.0;
const CLASH_BOUNCE: f32 = 1.6;
const CLASH_EDGE: f32 = 1.1;
const CLASH_STAGGER: f32 = 0.6;
const CLASH_SAMPLES: usize = 5;
const OTHER_STALK_WAITS: f32 = 0.26;
const BASE_WIDTH: f32 = 0.34;
const TIP_WIDTH: f32 = 0.22;
const LEAN_PUSH: f32 = 90.0;
const CUT_SPEED: f32 = 5.0;
const CUT_RELOAD: f32 = 0.5;
const TOOL_CUT: f32 = 0.6;
const STALK_CUT: f32 = 0.25;
const BARE_CUT: f32 = 0.8;
const PLATE_CUT: f32 = 0.35;
const PLATE_WIDTH: f32 = 0.75;
const MAX_CUT_SPEED: f32 = 14.0;
const TIP_MASS: f32 = 0.55;
const RECOIL: f32 = 0.35;
const SUBSTEPS: usize = 4;
const BLADE_ENTRY: f32 = 1.6;
const THRUST_RELOAD: f32 = 0.50;
const LEAST_VIGOR: f32 = 0.75;
const MAX_SHOVE: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    Empty,
}

#[derive(Clone, Copy, Debug)]
pub struct Limb {
    pub mount: f32,
    pub plated: bool,
    pub aim: f32,
    pub tip: Vec2,
    pub vel: Vec2,
    pub hold: Hold,
    pub held_for: f32,
    pub reload: f32,
    pub punch: f32,
    pub sore: f32,
    pub wind: f32,
    arc: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Blade {
    owner: usize,
    stalk: Option<f32>,
    root: Vec2,
    tip: Vec2,
    vel: Vec2,
    radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Socket {
    pub at: Vec2,
    pub out: Vec2,
    pub vel: Vec2,
}

impl Blade {
    fn middle(&self) -> Vec2 {
        (self.root + self.tip) * 0.5
    }

    fn meets(&self, other: &Blade) -> bool {
        (0..CLASH_SAMPLES).any(|i| {
            let along = other.root + (other.tip - other.root) * (i as f32 / (CLASH_SAMPLES - 1) as f32);
            segment_hits_disc(self.root, self.tip, along, self.radius + other.radius)
        })
    }
}

impl Limb {
    pub fn curve(&self, body: &SoftBody) -> [Vec2; TAIL_POINTS] {
        let root = body.mount_point(self.mount);
        let elbow = root + body.mount_dir(self.mount) * ((self.tip - root).len() * 0.55);
        core::array::from_fn(|i| {
            let u = i as f32 / (TAIL_POINTS - 1) as f32;
            let joint = root * ((1.0 - u) * (1.0 - u)) + elbow * (2.0 * u * (1.0 - u)) + self.tip * (u * u);
            body.beyond_rim(joint, JOINT_CLEARANCE)
        })
    }

    pub(crate) fn restrain(&mut self, body: &SoftBody) {
        let (root, out) = (body.mount_point(self.mount), body.mount_dir(self.mount));
        let span = self.tip - root;
        let angle = wrap_angle(span.angle() - out.angle());
        let shortest = SHORTEST * body.scale;
        if angle.abs() > SWIVEL || span.len() < shortest {
            let along = rotate(out, angle.clamp(-SWIVEL, SWIVEL));
            self.tip = root + along * span.len().max(shortest);
            self.halt(body, along.perp() * -angle.signum());
        }
        let clear = body.beyond_rim(self.tip, CLEARANCE * body.scale);
        if clear != self.tip {
            self.tip = clear;
            self.halt(body, (clear - body.com).normalized());
        }
    }

    fn halt(&mut self, body: &SoftBody, away: Vec2) {
        let sinking = (self.vel - body.point_velocity(self.tip)).dot(away).min(0.0);
        self.vel += away * -sinking;
    }

    fn sweep(&mut self, turn: f32, limit: f32, h: f32) {
        self.aim += turn;
        self.arc = if turn.abs() < limit * SWEEP_PACE {
            self.arc.signum() * (self.arc.abs() - WIND_FADE * h).max(0.0)
        } else if turn * self.arc < 0.0 {
            turn
        } else {
            (self.arc + turn).clamp(-1.0, 1.0)
        };
        self.wind = self.arc.abs();
    }

    fn knock_open(&mut self, body: &SoftBody, away: Vec2) {
        self.aim = SWIVEL * body.mount_dir(self.mount).perp().dot(away).signum();
        (self.arc, self.wind) = (0.0, 0.0);
        (self.punch, self.reload) = (0.0, CLASH_STAGGER);
    }

    fn winding_up(&self) -> bool {
        self.punch > 0.0 && self.punch < WINDUP
    }

    pub fn thrusting(&self) -> bool {
        (WINDUP..WINDUP + THRUST).contains(&self.punch)
    }

    pub fn outstretched(&self) -> bool {
        self.punch > WINDUP + THRUST * 0.45
    }

    pub fn thickness(&self, joint: usize) -> f32 {
        if self.plated && joint == TAIL_POINTS - 1 {
            return PLATE_WIDTH;
        }
        BASE_WIDTH + (TIP_WIDTH - BASE_WIDTH) * joint as f32 / (TAIL_POINTS - 1) as f32
    }

    fn crossed(&self, body: &SoftBody, from: Vec2, to: Vec2, radius: f32) -> bool {
        let curve = self.curve(body);
        (2..TAIL_POINTS).any(|i| segment_hits_disc(from, to, curve[i], radius + self.thickness(i) * body.scale))
    }

    pub fn direction(&self, body: &SoftBody) -> Vec2 {
        let c = self.curve(body);
        (c[TAIL_POINTS - 1] - c[TAIL_POINTS - 3]).normalized()
    }
}

impl PlayerCell {
    pub fn grabs(&self, _peer: i32) -> bool {
        false
    }

    pub(crate) fn shielded(&self, from: Vec2, to: Vec2) -> bool {
        self.limbs.iter().any(|l| l.plated && segment_hits_disc(from, to, l.tip, PLATE_WIDTH * self.body.scale))
    }

    pub fn on_limb(&self, slot: usize) -> bool {
        carrier(&self.organs, slot).is_some()
    }

    pub fn limb_of(&self, slot: usize) -> Option<&Limb> {
        let mount = self.organs[carrier(&self.organs, slot)?].angle_offset;
        self.limbs.iter().find(|l| l.mount == mount)
    }

    pub(crate) fn arm_slot(&self, limb: &Limb) -> usize {
        self.organs.iter().position(|o| o.kind == OrganKind::Limb && o.angle_offset == limb.mount).unwrap()
    }

    pub fn tool_on(&self, limb: &Limb) -> Option<usize> {
        let arm = self.arm_slot(limb);
        (0..self.organs.len()).find(|&slot| carrier(&self.organs, slot) == Some(arm))
    }

    fn load(&self, limb: &Limb) -> f32 {
        1.0 + TOOL_INERTIA * self.tool_on(limb).map_or(0.0, |slot| self.organs[slot].mass())
    }

    fn swing_cost(&self, limb: &Limb) -> Option<f32> {
        match self.organs[self.tool_on(limb)?].kind {
            OrganKind::Shock => Some(0.0),
            kind => kind.is_blade().then_some(STAB_ENERGY),
        }
    }

    pub fn socket(&self, slot: usize) -> Socket {
        let mount = self.organs[slot].angle_offset;
        match self.limb_of(slot) {
            Some(l) => Socket { at: l.tip, out: l.direction(&self.body), vel: l.vel },
            None => Socket { at: self.body.mount_point(mount), out: self.body.mount_dir(mount), vel: self.body.mount_velocity(mount) },
        }
    }

    pub(crate) fn sync_limbs(&mut self) {
        let mut grown: Vec<Limb> = Vec::new();
        for o in self.organs.iter().filter(|o| o.kind == OrganKind::Limb) {
            let old = self.limbs.iter().find(|l| l.mount == o.angle_offset).or_else(|| self.limbs.get(grown.len()));
            let sprout = Limb {
                mount: o.angle_offset,
                plated: false,
                aim: 0.0,
                tip: self.body.mount_point(o.angle_offset) + self.body.mount_dir(o.angle_offset),
                vel: self.vel,
                hold: Hold::Empty,
                held_for: 0.0,
                reload: 0.0,
                punch: 0.0,
                sore: 0.0,
                wind: 0.0,
                arc: 0.0,
            };
            let mut limb = Limb { mount: o.angle_offset, ..old.copied().unwrap_or(sprout) };
            limb.plated = self.tool_on(&limb).is_some_and(|slot| self.organs[slot].kind == OrganKind::Armor);
            grown.push(limb);
        }
        self.limbs = grown;
    }

    pub(crate) fn restrain_limbs(&mut self) {
        self.limbs.iter_mut().for_each(|l| l.restrain(&self.body));
    }

    pub fn limb_reach(&self, organ: &OrganSlot) -> f32 {
        let long = if self.mutated(Mutation::LongArm) { LONG_ARM } else { 1.0 };
        (REACH + REACH_PER_LEVEL * organ.power()) * long * self.body.scale.sqrt()
    }

    pub(crate) fn shove(&mut self, impulse: Vec2) {
        self.body.apply_impulse(self.body.com, impulse);
        self.follow_body();
    }
}

impl WorldSim {
    pub(crate) fn step_limbs(&mut self, dt: f32) -> Vec<Strike> {
        let mut strikes = Vec::new();
        for idx in self.turns() {
            if !self.players[idx].alive || self.players[idx].limbs.is_empty() {
                continue;
            }
            let mut limbs = core::mem::take(&mut self.players[idx].limbs);
            for k in 0..limbs.len() {
                if let Some(cost) = self.punches(idx, &limbs[k]) {
                    self.players[idx].energy -= cost;
                    limbs.iter_mut().for_each(|other| other.reload = other.reload.max(OTHER_STALK_WAITS));
                    limbs[k].punch = dt;
                }
                if limbs[k].winding_up() && !self.players[idx].input.shock {
                    let p = &mut self.players[idx];
                    let refund = p.swing_cost(&limbs[k]).map_or(0.0, |cost| cost * FEINT_REFUND);
                    p.energy = (p.energy + refund).min(p.max_energy);
                    (limbs[k].punch, limbs[k].reload) = (0.0, FEINT_RELOAD);
                }
                let vigor = LEAST_VIGOR + (1.0 - LEAST_VIGOR) * self.players[idx].organs[self.players[idx].arm_slot(&limbs[k])].power();
                let l = &mut limbs[k];
                l.reload = (l.reload - vigor * dt).max(0.0);
                l.sore = (l.sore - dt).max(0.0);
                if l.punch > 0.0 {
                    l.punch += dt;
                    if l.punch > WINDUP + THRUST {
                        (l.punch, l.reload) = (0.0, THRUST_RELOAD);
                    }
                }
                for _ in 0..SUBSTEPS {
                    self.swing(idx, l, dt / SUBSTEPS as f32, &mut strikes);
                    l.restrain(&self.players[idx].body);
                }
            }
            self.players[idx].limbs = limbs;
        }
        self.clash_blades();
        self.cut_limbs();
        strikes
    }

    fn punches(&self, idx: usize, l: &Limb) -> Option<f32> {
        let p = &self.players[idx];
        let ready = p.input.shock && p.stun <= 0.0 && !p.cocoon_active && l.punch == 0.0 && l.reload == 0.0;
        p.swing_cost(l).filter(|cost| ready && p.energy >= *cost)
    }

    fn blades(&self) -> Vec<Blade> {
        let mut blades = Vec::new();
        for (owner, p) in self.players.iter().enumerate().filter(|(_, p)| p.alive) {
            for rod in p.body.rods.iter().filter(|rod| rod.sharp) {
                let (root, tip) = crate::body::span(&p.body, rod);
                blades.push(Blade { owner, stalk: None, root, tip, vel: p.body.point_velocity(tip), radius: rod.radius * p.body.scale });
            }
            for (slot, o) in p.organs.iter().enumerate() {
                let (Some(l), Some((length, radius, true))) = (p.limb_of(slot), o.kind.rod()) else { continue };
                let tip = l.tip + l.direction(&p.body) * (length * p.body.scale);
                blades.push(Blade { owner, stalk: Some(l.mount), root: l.tip, tip, vel: l.vel, radius: radius * p.body.scale });
            }
        }
        blades
    }

    fn clash_blades(&mut self) {
        let blades: Vec<Blade> = self.blades().into_iter().filter(|b| b.stalk.is_some()).collect();
        for (i, a) in blades.iter().enumerate() {
            for b in &blades[i + 1..] {
                let level = (self.players[a.owner].y - self.players[b.owner].y).abs() <= LAYER_REACH;
                if a.owner != b.owner && level && !self.are_friends(a.owner, b.owner) && a.meets(b) {
                    self.clash(a, b);
                }
            }
        }
    }

    fn clash(&mut self, a: &Blade, b: &Blade) {
        let line = (b.middle() - a.middle()).normalized();
        let closing = (a.vel - b.vel).dot(line);
        if closing < CLASH_SPEED {
            return;
        }
        let load = |blade: &Blade| {
            let p = &self.players[blade.owner];
            p.load(p.limbs.iter().find(|l| Some(l.mount) == blade.stalk).unwrap())
        };
        let (load_a, load_b) = (load(a), load(b));
        let (force_a, force_b) = (load_a * a.vel.len(), load_b * b.vel.len());
        let impulse = closing * CLASH_BOUNCE * load_a * load_b / (load_a + load_b);
        for (blade, away, kick, beaten) in [
            (a, line * -1.0, impulse / load_a, force_a < force_b * CLASH_EDGE),
            (b, line, impulse / load_b, force_b < force_a * CLASH_EDGE),
        ] {
            let p = &mut self.players[blade.owner];
            for stalk in p.limbs.iter_mut().filter(|l| Some(l.mount) == blade.stalk) {
                stalk.vel += away * kick;
                if beaten {
                    stalk.knock_open(&p.body, away);
                }
            }
        }
        let at = (a.middle() + b.middle()) * 0.5;
        self.events.push(SimEvent::at(EVENT_BLOCK_CLANG, at, self.players[a.owner].y, closing / MAX_CUT_SPEED, line.angle()));
    }

    fn cut_limbs(&mut self) {
        if self.players.iter().all(|p| p.limbs.is_empty()) {
            return;
        }
        for blade in self.blades() {
            for idx in 0..self.players.len() {
                let p = &self.players[idx];
                if idx == blade.owner || !p.alive || (p.y - self.players[blade.owner].y).abs() > LAYER_REACH || self.are_friends(idx, blade.owner) {
                    continue;
                }
                let cuts = |l: &Limb| l.sore == 0.0 && (blade.vel - l.vel).len() > CUT_SPEED;
                let hit = p.limbs.iter().position(|l| (l.plated || cuts(l)) && l.crossed(&p.body, blade.root, blade.tip, blade.radius));
                let Some(k) = hit else { continue };
                let l = p.limbs[k];
                if l.plated {
                    self.fend(idx, &l, &blade);
                }
                if cuts(&l) {
                    self.players[idx].limbs[k].sore = CUT_RELOAD;
                    self.wound_limb(idx, k, blade.owner, 4.0 + (blade.vel - l.vel).len().min(MAX_CUT_SPEED) * 1.2);
                }
            }
        }
    }

    fn fend(&mut self, idx: usize, l: &Limb, blade: &Blade) {
        let face = l.direction(&self.players[idx].body);
        let closing = (l.vel - blade.vel).dot(face).clamp(0.0, MAX_SHOVE);
        let (mine, theirs) = (self.players[idx].body.mass, self.players[blade.owner].body.mass);
        let attacker = &mut self.players[blade.owner];
        let weight = match blade.stalk {
            Some(mount) => {
                for stalk in attacker.limbs.iter_mut().filter(|s| s.mount == mount) {
                    stalk.vel += face * closing;
                    if stalk.thrusting() {
                        stalk.punch = WINDUP + THRUST;
                    }
                }
                TIP_MASS
            }
            None => {
                let shared = mine * theirs / (mine + theirs);
                attacker.shove(face * (closing * shared));
                shared
            }
        };
        self.players[idx].shove(face * (-closing * weight));
    }

    pub(crate) fn wound_limb(&mut self, idx: usize, limb: usize, attacker: usize, damage: f32) {
        let p = &mut self.players[idx];
        if p.grace > 0.0 {
            return;
        }
        let l = p.limbs[limb];
        let (arm, tool, y, grown) = (p.arm_slot(&l), p.tool_on(&l), p.y, p.organs.len());
        let mut wounds = match tool {
            Some(plate) if l.plated => vec![(plate, damage * PLATE_CUT)],
            Some(tool) => vec![(tool, damage * TOOL_CUT), (arm, damage * STALK_CUT)],
            None => vec![(arm, damage * BARE_CUT)],
        };
        wounds.sort_by(|a, b| b.0.cmp(&a.0));
        let mut severed: Vec<OrganKind> = wounds.into_iter().filter_map(|(slot, share)| p.damage_organ_at(slot, share)).map(|(kind, _)| kind).collect();
        let arm_lost = !p.organs.iter().any(|o| o.kind == OrganKind::Limb && o.angle_offset == l.mount);
        if let Some(slot) = tool.filter(|_| arm_lost && p.organs.len() + 1 == grown) {
            severed.push(p.organs.remove(slot - usize::from(arm < slot)).kind);
            p.recompute_derived();
        }
        if l.plated {
            self.events.push(SimEvent::at(EVENT_BLOCK_CLANG, l.tip, y, damage / MAX_CUT_SPEED, l.vel.angle()));
        } else {
            p.body.wound(l.mount, if severed.is_empty() { 0.2 } else { 0.6 });
            self.harm(idx, attacker, damage * 0.2, Harm::Pierce);
            self.events.push(SimEvent::at(EVENT_PIERCE, l.tip, y, damage * 0.4, l.vel.angle()));
        }
        for kind in severed {
            self.events.push(SimEvent::at(EVENT_ORGAN_BREAK, l.tip, y, kind as u8 as f32, l.vel.angle()));
            self.spawn_pickup(PickupKind::TornOrgan, kind, l.tip, y, l.vel * 0.3, 7.0);
        }
    }

    fn swing(&mut self, idx: usize, l: &mut Limb, h: f32, strikes: &mut Vec<Strike>) {
        let p = &self.players[idx];
        let (arm, tool) = (p.arm_slot(l), p.tool_on(l));
        let load = p.load(l);
        let limit = TURN_SPEED / load * h;
        let root = p.body.mount_point(l.mount);
        let out = p.body.mount_dir(l.mount);
        let reach = p.limb_reach(&p.organs[arm]);
        let carried = p.body.point_velocity(l.tip);
        let goal = if p.stun > 0.0 || p.cocoon_active {
            l.sweep(0.0, limit, h);
            root + out * (reach * 0.4)
        } else {
            let want = Vec2::new(p.input.aim_x, p.input.aim_z) - root;
            let angle = wrap_angle(want.angle() - out.angle()).clamp(-SWIVEL, SWIVEL);
            l.sweep((angle - l.aim).clamp(-limit, limit), limit, h);
            let guard = if p.swing_cost(l).is_some() { GUARD_REACH } else { TOOL_REACH };
            let stretch = match (l.punch > 0.0, l.thrusting()) {
                (true, false) => reach * 0.25,
                (true, true) => reach * 1.1,
                (false, _) => want.len().clamp(0.9 * p.body.scale, reach * guard),
            };
            root + rotate(out, l.aim) * stretch
        };
        let muscle = 0.88 + 0.12 * p.organs[arm].power();
        let stiffness = if l.punch > 0.0 { THRUST_STIFFNESS } else { STIFFNESS };
        let pull = (goal - l.tip) * (stiffness * muscle / load) - (l.vel - carried) * DAMPING;
        l.vel = carried + (l.vel + pull * h - carried).clamp_len(TOP_SPEED / load);
        l.tip += l.vel * h;
        let y = p.y;
        let mass = p.body.mass;
        self.fluid.push(l.tip, l.vel * (0.02 * h * 60.0));
        self.players[idx].shove((pull * (-h * TIP_MASS * load * RECOIL)).clamp_len(mass * 0.12));

        self.lean(idx, l, h);
        let (span, limit) = (l.tip - root, reach * ELASTIC);
        if span.len() > limit {
            let outward = span.normalized();
            l.vel += outward * -(l.vel - carried).dot(outward).max(0.0);
            l.tip = root + outward * limit;
        }
        self.brace(l, y);
        self.contact(idx, l, tool, strikes);
    }

    fn brace(&mut self, l: &mut Limb, y: f32) {
        for o in self.obstacles.iter_mut().filter(|o| o.solid() && (o.y - y).abs() < LAYER_REACH) {
            let gap = l.tip - o.pos;
            if gap.len() < o.radius + 0.15 {
                let normal = gap.normalized();
                l.tip = o.pos + normal * (o.radius + 0.15);
                let closing = (o.vel - l.vel).dot(normal).max(0.0);
                l.vel += normal * (closing * 1.2);
                o.vel += normal * (-closing * TIP_MASS * 1.2 / o.mass());
            }
        }
    }

    fn lean(&mut self, idx: usize, l: &mut Limb, h: f32) {
        let me = &self.players[idx];
        let (y, scale, curve) = (me.y, me.body.scale, l.curve(&me.body));
        let mut shift = Vec2::ZERO;
        for i in 0..self.players.len() {
            let v = &self.players[i];
            if i == idx || !v.alive || (v.y - y).abs() > LAYER_REACH || (v.pos - l.tip).len() > v.body.reach() + REACH * scale {
                continue;
            }
            for (joint, at) in curve.iter().enumerate().take(TAIL_POINTS - 1).skip(3).step_by(2) {
                let body = &self.players[i].body;
                let surface = body.nearest_surface(*at);
                let sunk = if body.contains(*at) { surface.distance } else { -surface.distance };
                let depth = l.thickness(joint) * scale + sunk;
                if depth <= 0.0 {
                    continue;
                }
                shift += surface.normal * (depth * joint as f32 / TAIL_POINTS as f32 * 0.5);
                let push = surface.normal * (depth.min(0.6) * LEAN_PUSH * h);
                let v = &mut self.players[i];
                v.body.apply_impulse(surface.point, push * -1.0);
                v.follow_body();
                self.players[idx].shove(push);
            }
        }
        for o in self.obstacles.iter().filter(|o| o.solid() && (o.y - y).abs() < LAYER_REACH) {
            for (joint, at) in curve.iter().enumerate().take(TAIL_POINTS - 1).skip(3).step_by(2) {
                let gap = *at - o.pos;
                let depth = o.radius + l.thickness(joint) * scale - gap.len();
                if depth > 0.0 {
                    shift += gap.normalized() * (depth * joint as f32 / TAIL_POINTS as f32);
                }
            }
        }
        l.tip += shift.clamp_len(0.25);
    }

    fn contact(&mut self, idx: usize, l: &mut Limb, tool: Option<usize>, strikes: &mut Vec<Strike>) {
        let me = &self.players[idx];
        let y = me.y;
        let ahead = l.direction(&me.body);
        let (length, sharp) = tool.and_then(|t| me.organs[t].kind.rod().map(|r| (r.0 * me.organs[t].girth(), r.2))).unwrap_or((0.25, false));
        let point = l.tip + ahead * (length * me.body.scale);
        let elbow = l.curve(&me.body)[TAIL_POINTS / 2];
        for i in 0..self.players.len() {
            let v = &self.players[i];
            if i == idx || !v.alive || (v.y - y).abs() > LAYER_REACH || (v.pos - point).len() > v.body.reach() + 0.6 || v.shielded(elbow, point) {
                continue;
            }
            let Some(entry) = v.body.entry(elbow, point).filter(|_| v.body.contains(point)) else { continue };
            let inward = -entry.normal;
            let closing = (l.vel - v.body.point_velocity(entry.point)).dot(inward);
            let plated = v.find_covering_organ(entry.mount(), true, false).is_some();
            let sink = if sharp && !plated { 0.4 * length * self.players[idx].body.scale } else { 0.0 };
            l.tip += inward * -((point - entry.point).dot(inward) - sink).max(0.0);
            if closing <= 0.0 {
                continue;
            }
            let mass = if sharp { TIP_MASS * 0.7 } else { TIP_MASS * 1.2 };
            let bounce = if plated { 1.6 } else { 1.0 };
            l.vel += inward * (-closing * bounce);
            let v = &mut self.players[i];
            v.body.apply_impulse(entry.point, inward * (closing.min(MAX_SHOVE) * mass));
            v.follow_body();
            let Some(slot) = tool.filter(|_| sharp && closing > BLADE_ENTRY && l.thrusting() && !self.are_friends(idx, i)) else { continue };
            l.punch = WINDUP + THRUST;
            strikes.push(Strike {
                attacker: idx,
                victim: i,
                slot,
                kind: if plated { StrikeKind::Blocked } else { StrikeKind::Pierce },
                at: entry.point,
                mount: entry.mount(),
                closing_speed: closing,
                thrust: closing,
                impact_energy: closing * closing * 0.09,
            });
            let me = &mut self.players[idx];
            let arm = me.arm_slot(l);
            me.organs[arm].wear(0.02);
            return;
        }
    }
}
