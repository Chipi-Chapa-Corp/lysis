use crate::ai::{self, AiContext, Sight};
use crate::body::{LONGEST, NODES, ROUNDEST, SoftBody, node_mount};
use crate::builds::BUILDS;
use crate::combat::{Dart, HARMS, Ledger, Wave};
use crate::fluid::FluidGrid;
use crate::instinct::{Genes, GREENHORN};
use crate::genome::{CARRY_ARC, Genome, Mutation, Synergy, carrier, portable};
use crate::hit::{Bruise, Wound};
use crate::limb::Limb;
use crate::spatial::SpatialHash;
use crate::terrain::{Obstacle, ObstacleKind};
use crate::tongue::Tongue;
use crate::types::*;
use crate::wilds::{BossKind, FIRST_HAPPENING, Happening, HappeningKind};
use std::collections::VecDeque;

pub const WORLD_EXTENT: f32 = 72.0;
pub const INITIAL_ARENA_RADIUS: f32 = 44.0;
const RIVAL_RING: f32 = INITIAL_ARENA_RADIUS * 0.7;
const GOLDEN_ANGLE: f32 = 2.4;
const MAX_SOLO_RIVALS: usize = 4;
pub const DUEL_ARENA_RADIUS: f32 = 22.0;
const SUDDEN_DEATH_AFTER: f32 = 15.0;
const SUDDEN_DEATH_SQUEEZE: f32 = 0.65;
const SUDDEN_DEATH_RADIUS: f32 = 11.0;
const DUEL_SEAT: f32 = 7.5;
const DUEL_GRACE: f32 = 0.6;
const REMATCH_GRACE: f32 = 0.5;
const DUEL_SKILL: f32 = 0.46;
const DUEL_COVER: [(ObstacleKind, f32, f32, f32); 7] = [
    (ObstacleKind::Grain, 0.0, 9.5, 2.2),
    (ObstacleKind::Grain, 0.0, -9.5, 2.2),
    (ObstacleKind::Grain, 11.5, 6.5, 2.4),
    (ObstacleKind::Grain, -11.5, -6.5, 2.4),
    (ObstacleKind::Grain, 0.0, 17.0, 2.0),
    (ObstacleKind::Frustule, 10.0, -7.5, 1.6),
    (ObstacleKind::Frustule, -10.0, 7.5, 1.6),
];
const STARTER: [(OrganKind, f32); 2] = [(OrganKind::Spike, 0.0), (OrganKind::Flagellum, core::f32::consts::PI)];
pub const BOUT_WINS: u8 = 4;
pub const BOUT_POOL: [OrganKind; 6] = [OrganKind::Armor, OrganKind::Mandible, OrganKind::Needler, OrganKind::Toxin, OrganKind::Shock, OrganKind::Flagellum];
const LIMB_TOOLS: [OrganKind; 3] = [OrganKind::Armor, OrganKind::Needler, OrganKind::Shock];
pub const DETACH_WOUND: f32 = 0.64;
pub const SHORE_RADIUS: f32 = 12.0;
pub const MAX_PRIMITIVES: usize = 560;
const CLONE_ROOM: usize = 24;
const WHIMS: usize = 1000;
pub const MAX_ORGAN_LEVEL: u8 = 3;
pub const MAX_ORGANS: usize = 6;
const PLATE_HEALTH: f32 = 11.0;
const ORGAN_ROOM: f32 = 0.34;
pub const UPWELLING_RADIUS: f32 = 2.8;
pub const DEPTH_RELOAD: f32 = 5.0;
const INFANCY_SECONDS: f32 = 14.0;
const HUMBLE_DNA: f32 = 10.0;
const SOLO_SKILL: (f32, f32) = (0.24, 0.36);
const STARTING_RADIUS: f32 = 1.447;
const GIRTH_PER_MASS: f32 = 0.78;
pub const MAX_MASS: f32 = 9.0;
pub const MAX_PATCHES: usize = 4;
pub const PATCH_THRESHOLD: f32 = 0.22;
const PATCH_REACH: f32 = 0.85;
const PATCH_SIZE: f32 = 0.44;
const PATCH_SPACING: f32 = 0.45;
const PATCHED_SEVERITY: f32 = 0.35;
const PATCH_CLOSED: f32 = 0.02;
const PATCH_TOLL: f32 = 0.85;

#[derive(Clone, Debug)]
pub struct Primitive {
    pub active: bool,
    pub species: PrimitiveSpecies,
    pub owner_peer: i32,
    pub pos: Vec2,
    pub y: f32,
    pub target_depth: DepthLayer,
    pub vel: Vec2,
    pub heading: f32,
    pub radius: f32,
    pub hp: f32,
    pub phase: f32,
    pub captor: i32,
    pub digest: f32,
    pub stun: f32,
    pub spin: f32,
    pub chewed: f32,
}

impl Primitive {
    pub fn spawn(species: PrimitiveSpecies, pos: Vec2, depth: DepthLayer, radius: f32) -> Self {
        Self {
            active: true,
            species,
            owner_peer: 0,
            pos,
            y: depth.y_height(),
            target_depth: depth,
            vel: Vec2::ZERO,
            heading: pos.x * 1.7 + pos.y,
            radius,
            hp: if species == PrimitiveSpecies::Scavenger { 24.0 } else { 10.0 },
            phase: pos.x + pos.y * 2.3,
            captor: 0,
            digest: 0.0,
            stun: 0.0,
            spin: 0.0,
            chewed: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pickup {
    pub active: bool,
    pub kind: PickupKind,
    pub organ_kind: OrganKind,
    pub pos: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub value: f32,
    pub ttl: f32,
    pub captor: i32,
    pub digest: f32,
}

#[derive(Clone, Debug)]
pub struct SporeBomb {
    pub active: bool,
    pub owner_peer: i32,
    pub pos: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub radius: f32,
    pub max_radius: f32,
    pub damage: f32,
    pub ttl: f32,
    pub max_ttl: f32,
}

impl SporeBomb {
    pub fn concentration(&self, at: Vec2, reach: f32) -> f32 {
        let gap = (at - self.pos).len() - reach * 0.7;
        let fade = (self.ttl / self.max_ttl * 2.5).min(1.0);
        ((1.0 - gap / self.radius) * 1.6).clamp(0.0, 1.0) * fade
    }
}

#[derive(Clone, Debug)]
pub struct ElectricArc {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub drift: Vec2,
    pub intensity: f32,
    pub ttl: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraftPatch {
    pub angle: f32,
    pub size: f32,
    pub donor_peer: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldGraft {
    pub mount: f32,
    pub donor_peer: i32,
    pub amount: f32,
}

#[derive(Clone, Debug)]
pub struct PlayerCell {
    pub peer_id: i32,
    pub whim: i32,
    pub is_ai: bool,
    pub team: u8,
    pub alive: bool,
    pub respawn_timer: f32,
    pub pos: Vec2,
    pub y: f32,
    pub rise: f32,
    pub depth: DepthLayer,
    pub vel: Vec2,
    pub heading: f32,
    pub ang_vel: f32,
    pub body: SoftBody,
    pub mass: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub energy: f32,
    pub max_energy: f32,
    pub dna: f32,
    pub shore_progress: f32,
    pub cocoon_active: bool,
    pub cocoon_timer: f32,
    pub depth_cooldown: f32,
    pub shock_cooldown: f32,
    pub bomb_cooldown: f32,
    pub mitosis_cooldown: f32,
    pub grace: f32,
    pub bruises: Vec<Bruise>,
    pub wounds: Vec<Wound>,
    pub patches: Vec<GraftPatch>,
    pub held_graft: Option<HeldGraft>,
    pub last_attacker_peer: i32,
    pub aggro_timer: f32,
    pub hit_flash: f32,
    pub stun: f32,
    pub pressed: f32,
    pub chirp_timer: f32,
    pub tongues: Vec<Tongue>,
    pub tongue_cooldown: f32,
    pub organs: Vec<OrganSlot>,
    pub kills: u16,
    pub input: PlayerInput,
    pub genome: Genome,
    pub limbs: Vec<Limb>,
    pub boss: Option<BossKind>,
    pub build: usize,
    pub skill: f32,
    pub genes: Genes,
    pub helm: Option<f32>,
    pub quarry: i32,
    pub chase: f32,
    pub forsaken: i32,
    pub truce: f32,
    pub last_dive: i8,
    pub barrel: usize,
    pub parry: f32,
    pub parry_cooldown: f32,
    pub riposte: f32,
    pub inhale: f32,
    pub vacuole_cooldown: f32,
    pub dart_cooldown: f32,
    pub dash_cooldown: f32,
    pub charge: f32,
    pub was_charging: bool,
    pub dash_timer: f32,
    pub burst_dir: Vec2,
    pub burst_speed: f32,
    pub lunge_cooldown: f32,
    pub recovery: f32,
    pub strike_charge: f32,
    pub parry_hit: bool,
    pub was_parrying: bool,
    pub surge: f32,
    pub snared: f32,
    pub lunge: f32,
    pub finished: bool,
    pub was_jetting: bool,
    pub thrusters: u16,
    pub bleeding: f32,
    pub venom: f32,
    pub venom_peer: i32,
    pub venom_bite: f32,
    pub ramming: f32,
    pub latency: usize,
    pub hidden: bool,
    pub ambush: f32,
    pub exposure: [f32; HARMS],
    pub cascade_cooldown: f32,
    pub infancy: f32,
    pub ledger: Ledger,
}

impl PlayerCell {
    pub fn new(peer_id: i32, is_ai: bool, team: u8, pos: Vec2, depth: DepthLayer) -> Self {
        let mut cell = Self {
            peer_id,
            whim: 0,
            is_ai,
            team,
            alive: true,
            respawn_timer: 0.0,
            pos,
            y: depth.y_height(),
            rise: 0.0,
            depth,
            vel: Vec2::ZERO,
            heading: 0.0,
            ang_vel: 0.0,
            body: SoftBody::new(pos, 0.0, 1.0, 1.0, &[]),
            mass: 1.0,
            hp: 100.0,
            max_hp: 100.0,
            energy: 100.0,
            max_energy: 100.0,
            dna: 28.0,
            shore_progress: 0.0,
            cocoon_active: false,
            cocoon_timer: 0.0,
            depth_cooldown: 0.0,
            shock_cooldown: 0.0,
            bomb_cooldown: 0.0,
            mitosis_cooldown: 0.0,
            grace: 2.0,
            bruises: Vec::new(),
            wounds: Vec::new(),
            patches: Vec::new(),
            held_graft: None,
            last_attacker_peer: 0,
            aggro_timer: 0.0,
            hit_flash: 0.0,
            stun: 0.0,
            pressed: 0.0,
            chirp_timer: 0.0,
            tongues: Vec::new(),
            tongue_cooldown: 0.0,
            organs: STARTER.map(|(kind, at)| OrganSlot::new(kind, 1, at)).to_vec(),
            kills: 0,
            input: PlayerInput::default(),
            genome: Genome::default(),
            limbs: Vec::new(),
            boss: None,
            build: 0,
            skill: 0.6,
            genes: GREENHORN,
            helm: None,
            quarry: 0,
            chase: 0.0,
            forsaken: 0,
            truce: 0.0,
            last_dive: 0,
            barrel: 0,
            parry: 0.0,
            parry_cooldown: 0.0,
            riposte: 0.0,
            inhale: 0.0,
            vacuole_cooldown: 0.0,
            dart_cooldown: 0.0,
            dash_cooldown: 0.0,
            charge: 0.0,
            was_charging: false,
            dash_timer: 0.0,
            burst_dir: Vec2::ZERO,
            burst_speed: 0.0,
            lunge_cooldown: 0.0,
            recovery: 0.0,
            strike_charge: 0.0,
            parry_hit: false,
            was_parrying: false,
            surge: 0.0,
            snared: 0.0,
            lunge: 0.0,
            finished: false,
            was_jetting: false,
            thrusters: 0,
            bleeding: 0.0,
            venom: 0.0,
            venom_peer: 0,
            venom_bite: 0.0,
            ramming: 0.0,
            latency: ai::HUMAN_LATENCY,
            hidden: false,
            ambush: 0.0,
            exposure: [0.0; HARMS],
            cascade_cooldown: 0.0,
            infancy: if is_ai { 0.0 } else { INFANCY_SECONDS },
            ledger: Ledger::default(),
        };
        cell.recompute_derived();
        cell.body = SoftBody::new(pos, 0.0, cell.body_scale(), cell.base_mass(), &cell.organs);
        cell
    }

    fn duelist(seat: usize, peer_id: i32, is_ai: bool, team: u8) -> Self {
        let (x, heading) = if seat % 2 == 0 { (-DUEL_SEAT, 0.0) } else { (DUEL_SEAT, core::f32::consts::PI) };
        let mut cell = Self::new(peer_id, is_ai, team, Vec2::new(x, 0.0), DepthLayer::Pelagic);
        (cell.heading, cell.dna, cell.grace, cell.infancy) = (heading, 0.0, DUEL_GRACE, 0.0);
        cell.regrow_body();
        cell
    }

    pub(crate) fn regrow_from(&mut self, loadout: &[(OrganKind, f32)]) {
        self.organs.clear();
        for &(kind, at) in loadout {
            self.attach_or_upgrade_organ(kind, at);
        }
        self.energy = self.max_energy;
        self.regrow_body();
    }

    pub fn organ_power(&self, kind: OrganKind) -> f32 {
        let mut total = 0.0;
        for o in &self.organs {
            if o.kind == kind {
                total += o.power();
            }
        }
        total
    }

    pub fn hp_ratio(&self) -> f32 {
        (self.hp / self.max_hp).clamp(0.0, 1.0)
    }

    pub fn radius(&self) -> f32 {
        STARTING_RADIUS + (self.mass.sqrt() - 1.0) * GIRTH_PER_MASS
    }

    pub fn jetting(&self) -> bool {
        self.input.jet && self.stun <= 0.0 && self.energy > 4.0 && self.thrusters != 0
    }

    pub(crate) fn tick_timers(&mut self, dt: f32) {
        for t in [
            &mut self.depth_cooldown,
            &mut self.shock_cooldown,
            &mut self.bomb_cooldown,
            &mut self.mitosis_cooldown,
            &mut self.grace,
            &mut self.aggro_timer,
            &mut self.chirp_timer,
            &mut self.stun,
            &mut self.tongue_cooldown,
            &mut self.parry,
            &mut self.parry_cooldown,
            &mut self.riposte,
            &mut self.vacuole_cooldown,
            &mut self.dart_cooldown,
            &mut self.dash_cooldown,
            &mut self.dash_timer,
            &mut self.lunge_cooldown,
            &mut self.recovery,
            &mut self.surge,
            &mut self.snared,
            &mut self.lunge,
            &mut self.ramming,
            &mut self.ambush,
            &mut self.cascade_cooldown,
            &mut self.infancy,
        ]
        .into_iter()
        .chain(&mut self.exposure)
        {
            *t = (*t - dt).max(0.0);
        }
        self.hit_flash = (self.hit_flash - dt * 3.0).max(0.0);
        self.age_bruises(dt);
    }

    pub(crate) fn respawn(&mut self, pos: Vec2) {
        self.alive = true;
        self.hp = self.max_hp;
        self.energy = self.max_energy;
        self.depth = DepthLayer::Pelagic;
        self.y = self.depth.y_height();
        self.pos = pos;
        self.grace = 2.0;
        self.bruises.clear();
        self.wounds.clear();
        self.patches.clear();
        self.held_graft = None;
        (self.bleeding, self.venom, self.stun, self.inhale, self.surge, self.snared) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        (self.charge, self.was_charging, self.dash_timer) = (0.0, false, 0.0);
        (self.burst_dir, self.burst_speed, self.lunge_cooldown) = (Vec2::ZERO, 0.0, 0.0);
        (self.recovery, self.strike_charge, self.parry_hit, self.was_parrying) = (0.0, 0.0, false, false);
        self.exposure = [0.0; HARMS];
        self.infancy = if self.is_ai { 0.0 } else { INFANCY_SECONDS };
        self.regrow_body();
    }

    pub fn deepest_wound(&self) -> (f32, f32) {
        let depths = &self.body.wounds;
        let worst = (0..NODES).max_by(|&i, &j| depths[i].total_cmp(&depths[j])).unwrap();
        (node_mount(worst), depths[worst])
    }

    pub fn patch_deepest(&mut self, donor_peer: i32, amount: f32) -> bool {
        let (mount, depth) = self.deepest_wound();
        if depth < PATCH_THRESHOLD {
            return false;
        }
        let away = |at: f32| wrap_angle(at - mount).abs();
        for (i, depth) in self.body.wounds.iter_mut().enumerate() {
            let dist = away(node_mount(i));
            if dist < PATCH_REACH {
                let weight = 0.5 + 0.5 * (core::f32::consts::PI * dist / PATCH_REACH).cos();
                *depth = (*depth - amount * weight).max(0.0);
            }
        }
        self.wounds.iter_mut().filter(|w| away(w.angle) < PATCH_REACH).for_each(|w| w.severity *= PATCHED_SEVERITY);
        self.wounds.retain(|w| away(w.angle) >= PATCH_REACH || w.severity > PATCH_CLOSED);
        self.hp = self.hp.max(self.max_hp * (1.0 - self.body.max_wound() * PATCH_TOLL)).min(self.max_hp);
        self.patches.retain(|patch| away(patch.angle) >= PATCH_SPACING);
        if self.patches.len() >= MAX_PATCHES {
            self.patches.remove(0);
        }
        self.patches.push(GraftPatch { angle: mount, size: PATCH_SIZE, donor_peer });
        true
    }

    pub(crate) fn gape(&self) -> f32 {
        0.46 * self.body.scale
    }

    pub fn in_upwelling(&self) -> bool {
        (nearest_upwelling(self.pos) - self.pos).len() < UPWELLING_RADIUS
    }

    pub fn can_dive(&self, _way: i8) -> bool {
        false
    }

    fn base_mass(&self) -> f32 {
        (1.4 + self.mass * 0.6) * if self.mutated(Mutation::Featherweight) { 0.78 } else { 1.0 }
    }

    fn body_scale(&self) -> f32 {
        self.radius() / 1.12 * if self.mutated(Mutation::Gigantism) { 1.16 } else { 1.0 }
    }

    pub fn regrow_body(&mut self) {
        self.limbs.clear();
        let stretch = self.body.stretch;
        self.body = SoftBody::new(self.pos, self.heading, self.body_scale(), self.base_mass(), &self.organs);
        self.body.stretch = stretch;
        self.refit_body();
        self.vel = Vec2::ZERO;
        self.ang_vel = 0.0;
        self.rise = 0.0;
    }

    pub fn refit_body(&mut self) {
        self.body.fit(self.body_scale(), self.base_mass(), &self.organs);
        self.genome.synergies = Synergy::found_in(&self.organs);
        self.sync_limbs();
        self.sync_tongues();
    }

    pub fn recompute_derived(&mut self) {
        let armor = self.organ_power(OrganKind::Armor);
        let bulk = 1.0 + if self.mutated(Mutation::Gigantism) { 0.25 } else { 0.0 } - if self.mutated(Mutation::Featherweight) { 0.10 } else { 0.0 };
        let new_max_hp = (90.0 + self.mass * 22.0 + armor * PLATE_HEALTH) * bulk * self.boss.map_or(1.0, BossKind::toughness);
        if self.max_hp > 0.0 {
            self.hp = (self.hp / self.max_hp) * new_max_hp;
        } else {
            self.hp = new_max_hp;
        }
        self.max_hp = new_max_hp;
        self.max_energy = 100.0 + self.organ_power(OrganKind::Jet) * 14.0 + self.organ_power(OrganKind::Shock) * 8.0;
        self.energy = self.energy.min(self.max_energy);
        self.refit_body();
    }

    pub fn default_mount_angle(&self, kind: OrganKind) -> f32 {
        match kind {
            OrganKind::Armor => {
                // Mount perimeter bumper shields cleanly on horizontal flanks first: Left -> Right -> Rear -> Front
                let candidates = [
                    -core::f32::consts::FRAC_PI_2,
                    core::f32::consts::FRAC_PI_2,
                    core::f32::consts::PI,
                    0.0,
                ];
                for &ang in &candidates {
                    let occupied = self
                        .organs
                        .iter()
                        .any(|o| o.kind == OrganKind::Armor && wrap_angle(o.angle_offset - ang).abs() < 0.45);
                    if !occupied {
                        return ang;
                    }
                }
                -core::f32::consts::FRAC_PI_2
            }
            OrganKind::Spike => 0.0,
            OrganKind::Mandible => 0.0,
            OrganKind::Flagellum | OrganKind::Jet => core::f32::consts::PI,
            OrganKind::Toxin => -2.25,
            OrganKind::Shock => 0.92,
            OrganKind::Sucker => core::f32::consts::FRAC_PI_2,
            OrganKind::Limb => 0.6,
            OrganKind::Ocellus => -0.6,
            OrganKind::Needler => 0.35,
            OrganKind::Reflexor => 0.9,
            OrganKind::Vacuole => -1.25,
            OrganKind::Plastid => 2.2,
        }
    }

    pub fn merge_target(&self, kind: OrganKind, angle: f32) -> Option<usize> {
        let merge_arc = match kind {
            OrganKind::Flagellum => 0.09,
            OrganKind::Jet => 0.22,
            _ => 0.44,
        };
        self.organs
            .iter()
            .position(|o| o.kind == kind && wrap_angle(o.angle_offset - angle).abs() < merge_arc && o.level < MAX_ORGAN_LEVEL)
    }

    fn free_spot(&self, kind: OrganKind, angle: f32, moving: Option<usize>) -> f32 {
        let grafted = |o: &OrganSlot| o.kind == OrganKind::Limb && portable(kind) || kind == OrganKind::Limb && portable(o.kind);
        let taken: Vec<f32> = self.organs.iter().enumerate().filter(|(i, o)| Some(*i) != moving && !grafted(o)).map(|(_, o)| o.angle_offset).collect();
        let away = |at: f32, from: f32| wrap_angle(at - from).abs();
        let beside = taken.iter().flat_map(|at| [wrap_angle(at - ORGAN_ROOM), wrap_angle(at + ORGAN_ROOM)]);
        let free = core::iter::once(angle).chain(beside).filter(|&at| taken.iter().all(|&other| away(at, other) > ORGAN_ROOM - 1e-3));
        free.min_by(|a, b| away(*a, angle).total_cmp(&away(*b, angle))).unwrap()
    }

    pub fn attach_or_upgrade_organ(&mut self, kind: OrganKind, angle_offset: f32) -> bool {
        let angle = wrap_angle(angle_offset);
        match self.merge_target(kind, angle) {
            Some(slot) => self.organs[slot].upgrade(),
            None if self.organs.len() < MAX_ORGANS => {
                let spot = self.free_spot(kind, angle, None);
                self.organs.push(OrganSlot::new(kind, 1, spot));
            }
            None => return false,
        }
        self.recompute_derived();
        true
    }

    pub fn find_covering_organ(&self, local_angle: f32, only_armor: bool, only_weapon: bool) -> Option<usize> {
        let mut best_idx = None;
        let mut best_diff = f32::MAX;
        for (idx, o) in self.organs.iter().enumerate() {
            if only_armor && o.kind != OrganKind::Armor {
                continue;
            }
            if o.kind == OrganKind::Armor && (self.body.breached(local_angle) || carrier(&self.organs, idx).is_some()) {
                continue;
            }
            if only_weapon && o.kind != OrganKind::Spike && o.kind != OrganKind::Mandible {
                continue;
            }
            let diff = wrap_angle(o.angle_offset - local_angle).abs();
            if diff <= o.kind.block_arc() && diff < best_diff {
                best_diff = diff;
                best_idx = Some(idx);
            }
        }
        best_idx
    }

    pub fn damage_organ_at(&mut self, idx: usize, damage: f32) -> Option<(OrganKind, f32)> {
        if idx >= self.organs.len() {
            return None;
        }
        self.organs[idx].hp -= damage;
        if self.organs[idx].hp > 0.0 {
            return None;
        }
        let kind = self.organs[idx].kind;
        let world_ang = self.heading + self.organs[idx].angle_offset;
        if self.organs[idx].level > 1 {
            self.organs[idx].level -= 1;
            self.organs[idx].max_hp = kind.max_hp(self.organs[idx].level);
            self.organs[idx].hp = self.organs[idx].max_hp * 0.65;
        } else if self.organs.iter().enumerate().any(|(i, o)| i != idx && (o.kind.is_weapon() || !kind.is_weapon())) {
            self.organs.remove(idx);
        } else {
            self.organs[idx].hp = self.organs[idx].max_hp * 0.35;
            return None;
        }
        self.recompute_derived();
        Some((kind, world_ang))
    }

}

pub struct WorldSim {
    pub tick: u64,
    pub time: f32,
    pub mode: GameMode,
    pub phase: MatchPhase,
    pub arena_radius: f32,
    pub winner_peer: i32,
    pub fluid: FluidGrid,
    pub spatial: SpatialHash,
    pub primitives: Vec<Primitive>,
    pub players: Vec<PlayerCell>,
    pub pickups: Vec<Pickup>,
    pub bombs: Vec<SporeBomb>,
    pub arcs: Vec<ElectricArc>,
    pub events: Vec<SimEvent>,
    pub darts: Vec<Dart>,
    pub waves: Vec<Wave>,
    pub obstacles: Vec<Obstacle>,
    pub happening: Option<Happening>,
    pub happening_timer: f32,
    pub boss_timer: f32,
    pub boss_serial: i32,
    pub rain_timer: f32,
    pub(crate) sights: VecDeque<Sight>,
    pub wilds_enabled: bool,
    pub bout_scores: [u8; 2],
    pub bout_draft_peer: i32,
    pub bout_offer: [OrganKind; 3],
    pub bout_winner: i32,
    pub bout_loadouts: [Vec<(OrganKind, f32)>; 2],
    pub(crate) rng: Rng,
}

impl WorldSim {
    pub fn new(seed: u64, mode: GameMode) -> Self {
        let mut rng = Rng::new(seed);
        let mut primitives = Vec::with_capacity(MAX_PRIMITIVES);
        for i in 0..MAX_PRIMITIVES {
            let species = match i % 20 {
                0..=9 => PrimitiveSpecies::Photocyte,
                10..=15 => PrimitiveSpecies::Flagellate,
                16..=17 => PrimitiveSpecies::Scavenger,
                _ => PrimitiveSpecies::Parasite,
            };
            let angle = rng.range(0.0, core::f32::consts::TAU);
            let min_dist = if species == PrimitiveSpecies::Parasite { 16.0 } else { 5.0 };
            let dist = rng.range(min_dist, INITIAL_ARENA_RADIUS * 0.92);
            let pos = Vec2::from_angle(angle) * dist;
            let radius = match species {
                PrimitiveSpecies::Photocyte => rng.range(0.62, 0.96),
                PrimitiveSpecies::Flagellate => rng.range(0.46, 0.68),
                PrimitiveSpecies::Scavenger => rng.range(0.66, 0.86),
                PrimitiveSpecies::Parasite => rng.range(0.40, 0.56),
                PrimitiveSpecies::PlayerClone => 0.72,
            };
            let init_speed = if species == PrimitiveSpecies::Photocyte {
                rng.range(0.15, 0.55)
            } else {
                rng.range(1.2, 3.6)
            };
            let mut m = Primitive::spawn(species, pos, DepthLayer::Pelagic, radius);
            m.active = i < 75;
            m.vel = Vec2::from_angle(rng.range(0.0, core::f32::consts::TAU)) * init_speed;
            primitives.push(m);
        }

        let mut sim = Self {
            tick: 0,
            time: 0.0,
            mode,
            phase: MatchPhase::PlanktonRush,
            arena_radius: INITIAL_ARENA_RADIUS,
            winner_peer: 0,
            fluid: FluidGrid::new(WORLD_EXTENT),
            spatial: SpatialHash::new(8.0, MAX_PRIMITIVES),
            primitives,
            players: Vec::new(),
            pickups: Vec::with_capacity(256),
            bombs: Vec::with_capacity(64),
            arcs: Vec::with_capacity(64),
            events: Vec::with_capacity(64),
            darts: Vec::new(),
            waves: Vec::new(),
            obstacles: Vec::new(),
            happening: None,
            happening_timer: FIRST_HAPPENING,
            boss_timer: f32::MAX,
            boss_serial: 0,
            rain_timer: 9.0,
            sights: VecDeque::new(),
            wilds_enabled: true,
            bout_scores: [0, 0],
            bout_draft_peer: 0,
            bout_offer: [OrganKind::Armor, OrganKind::Needler, OrganKind::Toxin],
            bout_winner: 0,
            bout_loadouts: [Vec::new(), Vec::new()],
            rng,
        };

        if mode == GameMode::Duel {
            sim.banish_wilds();
            (sim.arena_radius, sim.phase) = (DUEL_ARENA_RADIUS, MatchPhase::Escalation);
            sim.obstacles = duel_cover();
            return sim;
        }

        for _ in 0..24 {
            let a = sim.rng.range(0.0, core::f32::consts::TAU);
            let d = sim.rng.range(6.0, INITIAL_ARENA_RADIUS * 0.85);
            sim.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, Vec2::from_angle(a) * d, DepthLayer::Pelagic.y_height(), Vec2::ZERO, 12.0);
        }
        sim.scatter_obstacles();

        sim
    }

    pub fn add_player(&mut self, peer_id: i32, is_ai: bool, team: u8) {
        if self.players.iter().any(|p| p.peer_id == peer_id) {
            return;
        }
        let idx = self.players.len();
        if self.mode == GameMode::Duel {
            let mut cell = PlayerCell::duelist(idx, peer_id, is_ai, team);
            cell.whim = self.rng.usize(WHIMS) as i32;
            if let Some(loadout) = self.bout_loadouts.get_mut(idx) {
                *loadout = cell.organs.iter().map(|o| (o.kind, o.angle_offset)).collect();
            }
            self.players.push(cell);
            return;
        }
        let (angle, dist) = if idx == 0 { (0.0, 0.0) } else { (idx as f32 * GOLDEN_ANGLE + 0.5, RIVAL_RING) };
        let pos = Vec2::from_angle(angle) * dist;
        let mut cell = PlayerCell::new(peer_id, is_ai, team, pos, DepthLayer::Pelagic);
        cell.whim = self.rng.usize(WHIMS) as i32;
        if is_ai {
            // Face tangentially around the reef (patrolling/grazing), NOT straight at the player's spawn!
            cell.heading = wrap_angle(angle + core::f32::consts::FRAC_PI_2);
        } else {
            // Brief spawn safety window so you can orient yourself and open the editor calmly
            cell.grace = 3.5;
        }
        self.obstacles.retain(|o| (o.pos - pos).len() > o.radius + 5.0);
        self.players.push(cell);
    }

    pub(crate) fn turns(&self) -> Vec<usize> {
        let seats = 0..self.players.len();
        if self.tick % 2 == 0 { seats.collect() } else { seats.rev().collect() }
    }

    pub fn banish_wilds(&mut self) {
        self.wilds_enabled = false;
        self.primitives.truncate(CLONE_ROOM);
        self.primitives.iter_mut().for_each(|m| m.active = false);
        self.pickups.clear();
    }

    pub fn remove_player(&mut self, peer_id: i32) {
        self.players.retain(|p| p.peer_id != peer_id);
    }

    pub fn king_peer(&self) -> i32 {
        self.players
            .iter()
            .filter(|p| p.alive && p.boss.is_none() && p.kills >= 1)
            .max_by(|a, b| a.kills.cmp(&b.kills).then(a.dna.total_cmp(&b.dna)))
            .map_or(0, |p| p.peer_id)
    }

    pub fn feast_pos(&self) -> Option<(Vec2, f32)> {
        self.happening.filter(|h| h.kind == HappeningKind::MarineSnow).map(|h| (h.at, h.left))
    }

    pub fn ensure_solo_rivals(&mut self, desired_ai: usize) {
        let existing_ai = self.players.iter().filter(|p| p.is_ai).count();
        let desired_ai = desired_ai.min(if self.mode == GameMode::Duel { 1 } else { MAX_SOLO_RIVALS });
        for i in existing_ai..desired_ai {
            let ai_id = -100 - (i as i32);
            let team = match self.mode {
                GameMode::Coop => 2,
                _ => (i as u8) + 2,
            };
            self.add_player(ai_id, true, team);
            if self.mode == GameMode::Duel {
                self.players.iter_mut().filter(|p| p.peer_id == ai_id).for_each(|p| p.skill = DUEL_SKILL);
                continue;
            }
            let build = self.rng.usize(BUILDS.len());
            self.adopt_build(ai_id, build, 1);
            let skill = self.rng.range(SOLO_SKILL.0, SOLO_SKILL.1);
            for p in self.players.iter_mut().filter(|p| p.peer_id == ai_id) {
                (p.dna, p.skill) = (HUMBLE_DNA, skill);
            }
        }
    }

    pub fn reset_duel_round(&mut self) {
        for (seat, p) in self.players.iter_mut().enumerate() {
            let fresh = PlayerCell::duelist(seat, p.peer_id, p.is_ai, p.team);
            let old = core::mem::replace(p, fresh);
            (p.whim, p.skill, p.genes, p.latency) = (self.rng.usize(WHIMS) as i32, old.skill, old.genes, old.latency);
            (p.kills, p.ledger, p.grace) = (old.kills, old.ledger, REMATCH_GRACE);
            if let Some(loadout) = self.bout_loadouts.get(seat).filter(|loadout| !loadout.is_empty()) {
                p.regrow_from(loadout);
            }
        }
        self.primitives.iter_mut().for_each(|m| m.active = false);
        self.pickups.clear();
        self.bombs.clear();
        self.arcs.clear();
        self.darts.clear();
        self.waves.clear();
        self.sights.clear();
        self.obstacles = duel_cover();
        (self.time, self.arena_radius) = (0.0, DUEL_ARENA_RADIUS);
    }

    pub fn finish_duel_round(&mut self, loser_peer: i32) {
        if self.bout_winner != 0 {
            return;
        }
        let seat = self.players.iter().position(|p| p.peer_id == loser_peer);
        let (true, Some(loser @ 0..=1)) = (self.players.len() > 1, seat) else {
            return self.reset_duel_round();
        };
        let winner = 1 - loser;
        self.bout_scores[winner] += 1;
        if self.bout_scores[winner] >= BOUT_WINS {
            (self.bout_winner, self.bout_draft_peer) = (self.players[winner].peer_id, 0);
            return;
        }
        self.bout_offer = self.roll_offer(loser);
        if self.players[loser].is_ai {
            let graft = self.pick_graft(loser);
            self.bout_loadouts[loser].push(graft);
        } else {
            self.bout_draft_peer = loser_peer;
        }
        self.reset_duel_round();
    }

    fn roll_offer(&mut self, seat: usize) -> [OrganKind; 3] {
        let mut tickets = BOUT_POOL.repeat(2);
        if self.bout_loadouts[seat].iter().any(|&(kind, _)| kind == OrganKind::Limb) {
            tickets.extend(LIMB_TOOLS);
        }
        core::array::from_fn(|_| {
            let drawn = tickets[self.rng.usize(tickets.len())];
            tickets.retain(|&kind| kind != drawn);
            drawn
        })
    }

    fn pick_graft(&mut self, seat: usize) -> (OrganKind, f32) {
        let kind = self.bout_offer[self.rng.usize(self.bout_offer.len())];
        let side = if self.rng.usize(2) == 0 { 1.0 } else { -1.0 };
        let loadout = &self.bout_loadouts[seat];
        let away = |from: f32, to: f32| wrap_angle(from - to).abs();
        let empty_handed = |at: f32| loadout.iter().all(|&(other, taken)| !portable(other) || away(at, taken) >= CARRY_ARC);
        let bare_limb = loadout.iter().find(|&&(other, at)| other == OrganKind::Limb && empty_handed(at));
        if let (OrganKind::Needler, Some(&(_, at))) = (kind, bare_limb) {
            return (kind, at);
        }
        let mount = side
            * match kind {
                OrganKind::Armor => 1.25,
                OrganKind::Limb => 0.65,
                OrganKind::Needler => 0.48,
                OrganKind::Toxin => 1.7,
                OrganKind::Shock => 0.95,
                OrganKind::Flagellum => 2.7,
                _ => 0.35,
            };
        let room = |at: f32| loadout.iter().map(|&(_, taken)| away(at, taken)).fold(f32::MAX, f32::min);
        (kind, if room(-mount) > room(mount) { -mount } else { mount })
    }

    pub fn apply_bout_graft(&mut self, peer_id: i32, offer_idx: usize, angle: f32) -> bool {
        let seat = self.players.iter().position(|p| p.peer_id == peer_id && p.peer_id == self.bout_draft_peer);
        let (Some(seat), Some(&kind)) = (seat, self.bout_offer.get(offer_idx)) else {
            return false;
        };
        self.bout_loadouts[seat].push((kind, wrap_angle(angle)));
        self.bout_draft_peer = 0;
        self.reset_duel_round();
        true
    }

    pub fn reset_bout(&mut self) {
        (self.bout_scores, self.bout_draft_peer, self.bout_winner) = ([0, 0], 0, 0);
        self.bout_loadouts = [STARTER.to_vec(), STARTER.to_vec()];
        self.reset_duel_round();
    }

    pub(crate) fn detach_unsupported_organs(&mut self, idx: usize) {
        let p = &mut self.players[idx];
        let unsupported = |&slot: &usize| {
            let root = carrier(&p.organs, slot).unwrap_or(slot);
            p.body.wound_at(p.organs[root].angle_offset) >= DETACH_WOUND
        };
        let loose: Vec<usize> = (0..p.organs.len()).filter(unsupported).collect();
        if loose.is_empty() {
            return;
        }
        let heading = p.heading;
        let torn: Vec<OrganSlot> = loose.into_iter().rev().map(|slot| p.organs.remove(slot)).collect();
        p.recompute_derived();
        for organ in torn {
            self.shed(idx, Some((organ.kind, heading + organ.angle_offset)));
        }
    }

    pub fn adopt_build(&mut self, peer_id: i32, build: usize, organs: usize) {
        for p in self.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.build = build;
            p.genes = BUILDS[build].genes;
            p.organs = BUILDS[build].plan.iter().take(organs).map(|&(kind, at)| OrganSlot::new(kind, 1, at)).collect();
            if p.organs.iter().all(|o| o.kind != OrganKind::Flagellum) {
                p.organs.push(OrganSlot::new(OrganKind::Flagellum, 1, core::f32::consts::PI));
            }
            p.recompute_derived();
            p.hp = p.max_hp;
        }
    }

    pub fn set_player_input(&mut self, peer_id: i32, input: PlayerInput) {
        if let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer_id && !p.is_ai) {
            p.input = input;
        }
    }

    pub fn try_buy_organ(&mut self, peer_id: i32, kind: OrganKind, angle_offset: f32) -> bool {
        let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer_id && p.alive) else {
            return false;
        };
        let cost = p.price(kind, wrap_angle(angle_offset));
        if p.dna < cost {
            return false;
        }
        if p.attach_or_upgrade_organ(kind, angle_offset) {
            p.dna -= cost;
            self.events.push(SimEvent {
                kind: EVENT_ORGAN_PICKUP,
                x: p.pos.x,
                y: p.y,
                z: p.pos.y,
                param_a: kind as u8 as f32,
                param_b: 1.0,
            });
            return true;
        }
        false
    }

    pub fn try_move_organ(&mut self, peer_id: i32, slot_idx: usize, new_angle: f32) -> bool {
        let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer_id && p.alive) else {
            return false;
        };
        if slot_idx >= p.organs.len() {
            return false;
        }
        p.organs[slot_idx].angle_offset = p.free_spot(p.organs[slot_idx].kind, wrap_angle(new_angle), Some(slot_idx));
        p.refit_body();
        true
    }

    pub fn try_remove_organ(&mut self, peer_id: i32, slot_idx: usize) -> bool {
        let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer_id && p.alive) else {
            return false;
        };
        if slot_idx >= p.organs.len() || p.organs.len() <= 1 {
            return false;
        }
        p.dna += p.resale(slot_idx);
        p.organs.remove(slot_idx);
        p.recompute_derived();
        true
    }

    pub fn shape_body(&mut self, peer_id: i32, stretch: f32) {
        if let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer_id && p.alive) {
            p.body.stretch = stretch.clamp(ROUNDEST, LONGEST);
            p.refit_body();
        }
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        core::mem::take(&mut self.events)
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.001, 0.05);
        self.tick += 1;
        self.time += dt;

        self.update_match_phase(dt);
        self.fluid.step(dt, self.time);
        self.step_ai_inputs(dt);
        self.step_abilities(dt);
        self.step_tongues(dt);
        let mut strikes = self.step_motion(dt);
        self.step_obstacles(dt);
        strikes.extend(self.step_limbs(dt));
        self.land_strikes(strikes);
        self.break_clinches(dt);
        self.step_live_shells();
        self.step_rams();
        self.step_darts(dt);
        self.hide_cells();
        self.step_genomes(dt);
        self.step_vitals(dt);
        self.step_primitives(dt);
        self.step_bombs(dt);
        self.step_pickups(dt);
        self.step_arcs(dt);
        self.step_waves(dt);
        if self.wilds_enabled {
            self.step_wilds(dt);
        }
        self.step_world_events(dt);
    }

    fn update_match_phase(&mut self, dt: f32) {
        if self.mode == GameMode::Duel {
            if self.time > SUDDEN_DEATH_AFTER {
                self.arena_radius = (self.arena_radius - SUDDEN_DEATH_SQUEEZE * dt).max(SUDDEN_DEATH_RADIUS);
            }
            return;
        }
        if self.phase == MatchPhase::Finished {
            return;
        }
        let max_dna = self.players.iter().map(|p| p.dna).fold(0.0_f32, f32::max);
        if self.time > 240.0 || max_dna >= 650.0 {
            self.phase = MatchPhase::DryingPuddle;
        } else if self.time > 60.0 || max_dna >= 220.0 {
            self.phase = MatchPhase::Escalation;
        } else {
            self.phase = MatchPhase::PlanktonRush;
        }

        if self.phase == MatchPhase::DryingPuddle {
            self.arena_radius = (self.arena_radius - dt * 1.15).max(SHORE_RADIUS + 8.0);
        }

        for p in &mut self.players {
            if !p.alive {
                continue;
            }
            if self.phase == MatchPhase::DryingPuddle && p.pos.len() < SHORE_RADIUS {
                p.shore_progress = (p.shore_progress + dt * 0.2).min(1.0);
                if p.shore_progress >= 1.0 && self.winner_peer == 0 {
                    self.winner_peer = p.peer_id;
                    self.phase = MatchPhase::Finished;
                }
            } else {
                p.shore_progress = (p.shore_progress - dt * 0.08).max(0.0);
            }
        }
    }

    fn step_ai_inputs(&mut self, dt: f32) {
        self.sights.push_front(Sight::of(&self.players, &self.darts));
        self.sights.truncate(ai::HUMAN_LATENCY + 1);

        for p in &mut self.players {
            if !p.is_ai || !p.alive {
                continue;
            }
            p.input.tether_toggle = false;
            p.input.absorb = false;
            if let Some(helm) = p.helm {
                p.input.move_x = ai::steer(p.heading, p.ang_vel, helm);
            }
            if (self.tick as i32 + p.whim).rem_euclid(ai::reaction_ticks(p.skill)) != 0 {
                continue;
            }
            let delay = p.latency.min(self.sights.len() - 1);
            let sight = self.sights[delay].projected(delay as f32 * dt);
            let ctx = AiContext {
                time: self.time,
                mode: self.mode,
                phase: self.phase,
                arena_radius: self.arena_radius,
                enemies: &sight.enemies,
                pickups: &self.pickups,
                primitives: &self.primitives,
                bombs: &self.bombs,
                darts: &sight.darts,
                obstacles: &self.obstacles,
            };
            ai::weigh_pursuit(p, &ctx, ai::reaction_ticks(p.skill) as f32 * dt);
            (p.input, p.helm) = ai::decide_input(p, &ctx);
            if p.boss.is_some() {
                continue;
            }
            if let Some((kind, at)) = ai::choose_next_upgrade(p) {
                let cost = p.price(kind, at);
                if p.attach_or_upgrade_organ(kind, at) {
                    p.dna -= cost;
                }
            }
        }
    }

    fn step_arcs(&mut self, dt: f32) {
        for a in &mut self.arcs {
            a.ttl -= dt;
            a.from[0] += a.drift.x * dt;
            a.from[2] += a.drift.y * dt;
        }
        self.arcs.retain(|a| a.ttl > 0.0);
    }

    fn step_world_events(&mut self, dt: f32) {
        self.rain_timer -= dt;
        if self.rain_timer <= 0.0 {
            self.rain_timer = self.rng.range(5.0, 11.0);
            let a = self.rng.range(0.0, core::f32::consts::TAU);
            let d = self.rng.range(0.0, self.arena_radius * 0.8);
            self.fluid.inject_vortex(Vec2::from_angle(a) * d, 14.0, 4.0, -18.0);
        }
    }

    pub(crate) fn spawn_pickup(
        &mut self,
        kind: PickupKind,
        organ_kind: OrganKind,
        pos: Vec2,
        y: f32,
        vel: Vec2,
        value: f32,
    ) -> Option<&mut Pickup> {
        if self.pickups.len() >= 240 {
            return None;
        }
        self.pickups.push(Pickup {
            active: true,
            kind,
            organ_kind,
            pos,
            y,
            vel,
            value,
            ttl: 45.0,
            captor: 0,
            digest: 0.0,
        });
        self.pickups.last_mut()
    }
}

fn duel_cover() -> Vec<Obstacle> {
    let place = |(i, &(kind, x, z, radius))| Obstacle::new(kind, Vec2::new(x, z), DepthLayer::Pelagic.y_height(), radius, (i as f32 + 0.5) / DUEL_COVER.len() as f32);
    DUEL_COVER.iter().enumerate().map(place).collect()
}

pub fn upwellings() -> [Vec2; 9] {
    core::array::from_fn(|i| match i {
        0..3 => Vec2::from_angle(i as f32 * core::f32::consts::TAU / 3.0 + 0.5) * 14.0,
        _ => Vec2::from_angle(i as f32 * core::f32::consts::TAU / 6.0) * 38.0,
    })
}

pub fn nearest_upwelling(pos: Vec2) -> Vec2 {
    upwellings().into_iter().min_by(|a, b| (*a - pos).len_sq().total_cmp(&(*b - pos).len_sq())).unwrap()
}

#[inline]
pub(crate) fn wrap_angle(mut a: f32) -> f32 {
    while a > core::f32::consts::PI {
        a -= core::f32::consts::TAU;
    }
    while a < -core::f32::consts::PI {
        a += core::f32::consts::TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulates_thousand_primitives_fast_and_stably() {
        let mut sim = WorldSim::new(42, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(4);
        assert!(sim.primitives.iter().filter(|p| p.active).count() >= 50);

        let start = std::time::Instant::now();
        for _ in 0..120 {
            sim.step(1.0 / 60.0);
        }
        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 500, "120 ticks took {}ms", elapsed.as_millis());
        assert!(sim.players.iter().all(|p| p.pos.x.is_finite() && p.pos.y.is_finite()));
    }

    fn crowded_pool(calm_water: bool) -> WorldSim {
        let mut sim = WorldSim::new(42, GameMode::Ffa);
        sim.fluid.calm_water = calm_water;
        sim.ensure_solo_rivals(5);
        sim.players.iter_mut().for_each(|p| p.dna = 200.0);
        sim
    }

    fn water_is_still(sim: &WorldSim) -> bool {
        let mut field = vec![1; crate::GRID_SIZE * crate::GRID_SIZE * 8];
        sim.fluid.write_velocities(&mut field);
        field.iter().all(|byte| *byte == 0) && upwellings().into_iter().all(|at| sim.fluid.sample(at) == Vec2::ZERO)
    }

    #[test]
    fn calm_water_never_moves_under_upwellings_tails_and_fights() {
        let mut calm = crowded_pool(true);
        for tick in 0..3600 {
            calm.step(1.0 / 60.0);
            assert!(tick % 600 != 0 || water_is_still(&calm), "calm water moves at tick {tick}");
        }
        assert!(water_is_still(&calm));
        assert!(calm.players.iter().any(|p| p.ledger.taken > 0.0), "the crowd must have fought");
        let mut real = crowded_pool(false);
        real.step(1.0 / 60.0);
        assert!(!water_is_still(&real));
    }

    #[test]
    fn a_pool_without_wilds_stays_empty_and_a_normal_one_does_not() {
        let mut sim = crowded_pool(true);
        assert!(sim.wilds_enabled);
        sim.banish_wilds();
        (sim.boss_timer, sim.happening_timer) = (1.0, 1.0);
        sim.players.truncate(1);
        for _ in 0..600 {
            sim.step(1.0 / 60.0);
        }
        assert!(sim.primitives.iter().all(|m| !m.active) && sim.happening.is_none());
        assert!(sim.pickups.iter().all(|k| k.kind == PickupKind::Heal), "only mats may feed a banished pond");
        assert_eq!(sim.players.len(), 1, "no boss may come");
    }

    #[test]
    fn a_name_brings_no_luck() {
        let fight = |peers: [i32; 2]| {
            let mut sim = WorldSim::new(9, GameMode::Ffa);
            for (i, peer) in peers.into_iter().enumerate() {
                sim.add_player(peer, true, i as u8);
                sim.adopt_build(peer, 6, 6);
                sim.players[i].pos = Vec2::new(i as f32 * 12.0 - 6.0, 0.0);
                (sim.players[i].depth, sim.players[i].y) = (DepthLayer::Pelagic, 0.0);
                sim.players[i].regrow_body();
            }
            (0..900).for_each(|_| sim.step(1.0 / 60.0));
            sim.players.iter().map(|p| (p.pos, p.hp, p.ledger.taken)).collect::<Vec<_>>()
        };
        let story = fight([-1, -2]);
        assert_eq!(story, fight([-2, -1]));
        assert_eq!(story, fight([-740, -31]));
        assert!(story.iter().any(|cell| cell.2 > 0.0));
    }

    #[test]
    fn organ_merges_and_grows_up_to_max_level() {
        let mut cell = PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic);
        let initial_level = cell.organs.iter().find(|o| o.kind == OrganKind::Spike).unwrap().level;
        assert_eq!(initial_level, 1);
        for _ in 0..10 {
            cell.attach_or_upgrade_organ(OrganKind::Spike, 0.0);
        }
        let grown = cell.organs.iter().find(|o| o.kind == OrganKind::Spike).unwrap().level;
        assert_eq!((grown, MAX_ORGAN_LEVEL), (3, 3));
    }

    #[test]
    fn a_newborn_affords_one_organ_and_never_carries_more_than_six() {
        let mut sim = alone();
        assert_eq!(sim.players[0].dna, 28.0);
        assert!(sim.try_buy_organ(1, OrganKind::Mandible, 1.2));
        assert!(!sim.try_buy_organ(1, OrganKind::Flagellum, 2.4));

        sim.players[0].dna = 500.0;
        let bought = [-1.2, 0.6, -0.6, 1.8].map(|at| sim.try_buy_organ(1, OrganKind::Ocellus, at));
        assert_eq!(bought, [true, true, true, false]);
        assert_eq!((sim.players[0].organs.len(), MAX_ORGANS), (6, 6));
    }

    #[test]
    fn the_king_is_the_living_cell_with_most_kills_then_most_dna() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        (1..=4).for_each(|peer| sim.add_player(peer, false, peer as u8));
        assert_eq!(sim.king_peer(), 0);

        for (p, (kills, dna)) in sim.players.iter_mut().zip([(1, 900.0), (3, 10.0), (3, 40.0), (5, 0.0)]) {
            (p.kills, p.dna) = (kills, dna);
        }
        assert_eq!(sim.king_peer(), 4);
        sim.players[3].alive = false;
        assert_eq!(sim.king_peer(), 3);
        sim.players[2].boss = Some(BossKind::Matriarch);
        assert_eq!(sim.king_peer(), 2);
    }

    #[test]
    fn only_marine_snow_is_a_feast() {
        let mut sim = alone();
        assert_eq!(sim.feast_pos(), None);
        for kind in HappeningKind::ALL {
            let at = Vec2::new(4.0, -7.0);
            sim.happening = Some(Happening { kind, at, y: 0.0, angle: 0.0, left: 2.5, vent: Vec2::ZERO });
            assert_eq!(sim.feast_pos(), (kind == HappeningKind::MarineSnow).then_some((at, 2.5)));
        }
    }

    #[test]
    fn network_snapshot_carries_deformed_bodies_and_ecosystem() {
        let mut host = WorldSim::new(99, GameMode::Teams);
        for (peer, team) in [(1, 1), (2, 1), (3, 2)] {
            host.add_player(peer, false, team);
            host.set_player_input(peer, PlayerInput { move_z: -1.0, move_x: 0.4, ..Default::default() });
        }
        host.players[0].dna = 200.0;
        host.try_buy_organ(1, OrganKind::Flagellum, 2.6);
        for _ in 0..40 {
            host.step(1.0 / 60.0);
        }
        let bytes = host.encode_network_snapshot();
        let mut client = WorldSim::new(1, GameMode::Teams);
        assert!(client.apply_network_snapshot(&bytes));
        assert!(!client.apply_network_snapshot(&bytes[..bytes.len() - 3]), "truncated packets must be rejected");
        assert!(client.apply_network_snapshot(&bytes));
        assert_eq!(client.tick, host.tick);
        for (h, c) in host.players.iter().zip(&client.players) {
            assert_eq!(h.peer_id, c.peer_id);
            assert_eq!(h.body.tails.len(), c.body.tails.len());
            for (a, b) in h.body.nodes.iter().zip(&c.body.nodes) {
                assert!((a.pos - b.pos).len() < 0.003 && (a.vel - b.vel).len() < 0.01);
            }
        }
        let alive = |s: &WorldSim| s.primitives.iter().filter(|m| m.active).map(|m| m.species as u8).collect::<Vec<_>>();
        assert_eq!(alive(&host), alive(&client));

        for _ in 0..3 {
            host.step(1.0 / 60.0);
            client.predict(1.0 / 60.0);
        }
        for (h, c) in host.players.iter().zip(&client.players) {
            assert!((h.pos - c.pos).len() < 0.05, "prediction drifted {:?} vs {:?}", h.pos, c.pos);
        }
    }

    #[test]
    fn no_magic_abilities_without_organs_and_wad_steering_works() {
        let mut sim = WorldSim::new(77, GameMode::Ffa);
        sim.add_player(1, false, 1);
        assert_eq!(sim.players[0].organ_power(OrganKind::Shock), 0.0);
        assert_eq!(sim.players[0].organ_power(OrganKind::Toxin), 0.0);
        assert_eq!(sim.players[0].organ_power(OrganKind::Jet), 0.0);

        // Press Shock + Bomb + Jet without owning those organs -> MUST do nothing!
        sim.set_player_input(
            1,
            PlayerInput {
                move_x: 1.0, // Steer right (D)
                move_z: -1.0, // Forward thrust (W)
                aim_x: 10.0,
                aim_z: 0.0,
                jet: true,
                shock: true,
                toxin_bomb: true,
                ..Default::default()
            },
        );
        let h_before = sim.players[0].heading;
        for _ in 0..30 {
            sim.step(1.0 / 60.0);
        }
        assert!(sim.arcs.is_empty(), "Must not emit Shock without Shock organ!");
        assert!(sim.bombs.is_empty(), "Must not throw Acid Bomb without Toxin organ!");
        assert!(sim.players[0].heading > h_before + 0.05, "D key must steer heading clockwise!");
        assert!(sim.players[0].vel.len() > 1.5, "W key must thrust forward, got {:?}", sim.players[0].vel);

        // Now attach Toxin + Shock -> RMB & LMB MUST fire!
        sim.players[0].dna = 200.0;
        assert!(sim.try_buy_organ(1, OrganKind::Toxin, -1.6));
        assert!(sim.try_buy_organ(1, OrganKind::Shock, 1.2));
        sim.step(1.0 / 60.0);
        assert!(!sim.arcs.is_empty(), "Shock must fire once Shock organ is attached!");
        assert!(!sim.bombs.is_empty(), "Acid Bomb must fire once Toxin organ is attached!");
    }

    #[test]
    fn player_is_not_spawn_killed_when_idle() {
        for seed in 0..12 {
            let mut sim = WorldSim::new(seed, GameMode::Ffa);
            sim.add_player(1, false, 1);
            sim.ensure_solo_rivals(5);
            for _ in 0..780 {
                sim.step(1.0 / 60.0);
            }
            let p = &sim.players[0];
            assert!(p.hp > p.max_hp * 0.7, "seed {seed}: a newborn was mauled to {} of {}", p.hp, p.max_hp);
        }
    }

    #[test]
    fn toxin_cloud_costs_energy_deals_dot_with_zero_knockback() {
        let after_half_a_second = |toxin_bomb: bool| {
            let mut sim = WorldSim::new(11, GameMode::Ffa);
            sim.add_player(1, false, 1);
            sim.add_player(2, false, 2);
            sim.primitives.iter_mut().for_each(|m| m.active = false);
            sim.players[0].pos = Vec2::ZERO;
            sim.players[0].heading = 0.0;
            sim.players[0].attach_or_upgrade_organ(OrganKind::Toxin, core::f32::consts::FRAC_PI_2);
            sim.players[1].pos = Vec2::new(0.0, 2.6);
            sim.players[1].heading = 0.0;
            sim.players[1].vel = Vec2::ZERO;
            sim.players[1].grace = 0.0;
            sim.set_player_input(1, PlayerInput { toxin_bomb, ..Default::default() });
            for _ in 0..30 {
                sim.step(1.0 / 60.0);
            }
            sim
        };
        let (calm, poisoned) = (after_half_a_second(false), after_half_a_second(true));
        assert!(poisoned.players[0].energy < calm.players[0].energy - 5.0, "Toxin cloud must cost real energy!");
        assert!(!poisoned.bombs.is_empty(), "Toxin cloud must linger in water!");
        assert!(poisoned.players[1].hp < calm.players[1].hp - 4.0, "Toxin cloud must deal real DoT: {} vs {}", poisoned.players[1].hp, calm.players[1].hp);
        let shove = (poisoned.players[1].vel - calm.players[1].vel).len();
        assert!(shove < 0.7, "Toxin cloud must NOT cause pinball knockback, shove={shove}");
    }

    #[test]
    fn discharge_reaches_a_rival_on_any_side_without_crossing_the_shooter() {
        for k in 0..12 {
            let mut sim = alone();
            sim.players[0].organs = vec![OrganSlot::new(OrganKind::Shock, 1, 0.9)];
            sim.players[0].recompute_derived();
            sim.add_player(2, false, 2);
            (sim.players[1].pos, sim.players[1].grace) = (Vec2::from_angle(k as f32 * 0.5236) * 4.6, 0.0);
            sim.players[1].organs = vec![OrganSlot::new(OrganKind::Flagellum, 1, core::f32::consts::PI)];
            sim.players[1].regrow_body();
            let hp = sim.players[1].hp;
            sim.set_player_input(1, PlayerInput { shock: true, ..Default::default() });
            sim.step(1.0 / 60.0);
            assert!(sim.players[1].hp < hp, "side {k}: the rival must be struck");
            let arc = &sim.arcs[0];
            let (from, to) = (Vec2::new(arc.from[0], arc.from[2]), Vec2::new(arc.to[0], arc.to[2]));
            for step in 1..20 {
                let at = from + (to - from) * (step as f32 / 20.0);
                let body = &sim.players[0].body;
                assert!(!body.contains(at) || body.nearest_surface(at).distance < 0.12, "side {k}: bolt runs through its owner");
            }
        }
    }

    #[test]
    fn the_pond_is_one_flat_layer_nobody_can_leave() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(9);
        assert_eq!(sim.players.len(), 1 + MAX_SOLO_RIVALS);
        assert!(sim.players.iter().all(|p| p.y == 0.0 && p.pos.len() < INITIAL_ARENA_RADIUS - 8.0));
        assert!(sim.primitives.iter().all(|m| m.y == 0.0) && sim.pickups.iter().all(|k| k.y == 0.0));
        for spot in upwellings() {
            let mut sim = alone();
            sim.players[0].pos = spot;
            sim.players[0].regrow_body();
            for delta in [1, -1] {
                sim.set_player_input(1, PlayerInput { depth_delta: delta, ..Default::default() });
                (0..30).for_each(|_| sim.step(1.0 / 60.0));
                assert_eq!(sim.players[0].depth, DepthLayer::Pelagic);
            }
        }
        sim.players[0].respawn(Vec2::ZERO);
        assert_eq!((sim.players[0].depth, sim.players[0].y), (DepthLayer::Pelagic, 0.0));
    }

    #[test]
    fn an_idle_pond_has_no_whirlpools() {
        let mut sim = alone();
        (sim.wilds_enabled, sim.rain_timer) = (false, f32::MAX);
        sim.players.clear();
        let mut open_water = FluidGrid::new(WORLD_EXTENT);
        for _ in 0..300 {
            sim.step(1.0 / 60.0);
            open_water.step(1.0 / 60.0, sim.time);
        }
        let currents = |fluid: &FluidGrid| {
            let mut field = vec![0; crate::GRID_SIZE * crate::GRID_SIZE * 8];
            fluid.write_velocities(&mut field);
            field
        };
        assert!(currents(&sim.fluid) == currents(&open_water), "something stirs an empty pond");
    }

    #[test]
    fn solo_rivals_hatch_humble_and_no_boss_ever_comes() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(5);
        for rival in sim.players.iter().filter(|p| p.is_ai) {
            assert!(rival.organs.len() <= 3 && rival.organs.iter().all(|o| o.level == 1));
            assert!(rival.dna == HUMBLE_DNA && (SOLO_SKILL.0..SOLO_SKILL.1).contains(&rival.skill));
        }
        for _ in 0..9000 {
            sim.step(1.0 / 60.0);
            assert!(sim.players.iter().all(|p| p.boss.is_none()));
        }
    }

    #[test]
    fn body_grows_with_food_and_reshapes_without_changing_volume() {
        let mut sim = alone();
        let span = |sim: &WorldSim| (sim.players[0].body.mount_point(0.0) - sim.players[0].body.mount_point(core::f32::consts::PI)).len();
        let rest = |sim: &mut WorldSim| (0..90).for_each(|_| sim.settle(1, 1.0 / 60.0));
        rest(&mut sim);
        let (length, area) = (span(&sim), sim.players[0].body.area());
        sim.shape_body(1, 1.3);
        rest(&mut sim);
        assert!((span(&sim) / length - 1.3).abs() < 0.05, "stretched {}", span(&sim) / length);
        assert!((sim.players[0].body.area() / area - 1.0).abs() < 0.03);
        sim.shape_body(1, 1.0);
        sim.players[0].mass = MAX_MASS;
        sim.players[0].recompute_derived();
        rest(&mut sim);
        assert!(span(&sim) / length > 1.8, "a feasted cell must be about twice as long, {}", span(&sim) / length);
    }

    #[test]
    fn shock_is_short_range_and_respects_long_cooldown() {
        let mut sim = WorldSim::new(15, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.add_player(2, false, 2);
        sim.players[0].attach_or_upgrade_organ(OrganKind::Shock, 0.9);
        sim.players[0].pos = Vec2::ZERO;
        sim.players[1].pos = Vec2::new(10.0, 0.0); // 10m away — OUT of short shock range!

        let hp_before = sim.players[1].hp;
        sim.set_player_input(1, PlayerInput { shock: true, ..Default::default() });
        sim.step(1.0 / 60.0);
        assert_eq!(sim.players[1].hp, hp_before, "Shock must NOT auto-hit enemies 10m away!");
        assert!(sim.players[0].shock_cooldown >= 2.0, "Shock must have real cooldown >= 2.0s!");
    }

    #[test]
    fn flagella_and_armor_meaningfully_change_top_speed() {
        let measure_speed = |extra_tails: usize, armors: usize, remove_tail: bool| -> f32 {
            let mut sim = WorldSim::new(3, GameMode::Ffa);
            sim.add_player(1, false, 1);
            if remove_tail {
                let tail_i = sim.players[0].organs.iter().position(|o| o.kind == OrganKind::Flagellum).unwrap();
                sim.players[0].organs.remove(tail_i);
            }
            for k in 0..extra_tails {
                let ang = core::f32::consts::PI + (k as f32 + 1.0) * 0.25 * if k % 2 == 0 { 1.0 } else { -1.0 };
                sim.players[0].attach_or_upgrade_organ(OrganKind::Flagellum, ang);
            }
            for k in 0..armors {
                let ang = if k == 0 { -core::f32::consts::FRAC_PI_2 } else { core::f32::consts::FRAC_PI_2 };
                sim.players[0].attach_or_upgrade_organ(OrganKind::Armor, ang);
            }
            sim.players[0].recompute_derived();
            sim.set_player_input(1, PlayerInput { move_z: -1.0, ..Default::default() });
            for _ in 0..180 {
                sim.step(1.0 / 60.0);
            }
            sim.players[0].vel.len()
        };

        let (none, one, two, tank) =
            (measure_speed(0, 0, true), measure_speed(0, 0, false), measure_speed(1, 0, false), measure_speed(0, 2, false));
        assert!(one > none * 1.6, "one tail {one:.1} vs none {none:.1}");
        assert!(two > one * 1.12, "two tails {two:.1} vs one {one:.1}");
        assert!(tank < one * 0.97, "tank {tank:.1} vs starter {one:.1}");
    }

    #[test]
    fn weapon_vs_weapon_head_on_clash_parries_and_chips_durability() {
        let mut sim = duel(OrganKind::Spike);
        let hp_before = [sim.players[0].hp, sim.players[1].hp];
        let spike_before = sim.players[0].organs[0].hp;
        let mut rebound = [0.0_f32; 2];
        for _ in 0..30 {
            sim.step(1.0 / 60.0);
            rebound = [rebound[0].max(-sim.players[0].vel.x), rebound[1].max(sim.players[1].vel.x)];
        }
        assert_eq!([sim.players[0].hp, sim.players[1].hp], hp_before);
        assert!(sim.players[0].organs[0].hp < spike_before);
        assert!(rebound.iter().all(|v| *v > 1.5), "blades must rebound, {rebound:?}");
        assert!(sim.events.iter().any(|e| e.kind == EVENT_BLOCK_CLANG));
    }

    #[test]
    fn harder_ram_hurts_more() {
        let damage_at = |speed: f32| {
            let mut sim = duel(OrganKind::Toxin);
            sim.players[0].vel = Vec2::new(speed, 0.0);
            sim.players[1].vel = Vec2::ZERO;
            let before = sim.players[1].hp;
            for _ in 0..70 {
                sim.step(1.0 / 60.0);
            }
            before - sim.players[1].hp
        };
        let (slow, fast) = (damage_at(4.2), damage_at(12.0));
        assert!(slow < 3.0, "rubbing against a rival must be harmless: {slow}");
        assert!(fast > 4.0 * slow.max(1.75), "a charge must cost a rival a real chunk of life: {fast}");
    }

    #[test]
    fn shocked_cell_keeps_drifting_but_cannot_swim() {
        let mut sim = WorldSim::new(15, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.set_player_input(1, PlayerInput { move_z: -1.0, ..Default::default() });
        for _ in 0..120 {
            sim.step(1.0 / 60.0);
        }
        let cruising = sim.players[0].vel.len();
        sim.players[0].stun = 0.75;
        sim.step(1.0 / 60.0);
        assert!(sim.players[0].vel.len() > cruising * 0.9, "a shock must not erase momentum");
        for _ in 0..40 {
            sim.step(1.0 / 60.0);
        }
        assert!(sim.players[0].vel.len() < cruising * 0.75, "a paralysed cell must coast down");
    }

    #[test]
    fn food_enters_only_through_the_mouth_and_stays_visible_inside_while_digested() {
        let served_at = |at: Vec2| {
            let mut sim = alone();
            sim.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, at, 0.0, Vec2::ZERO, 12.0);
            let dna = sim.players[0].dna;
            for _ in 0..20 {
                sim.step(1.0 / 60.0);
            }
            (sim.pickups[0].captor, sim.players[0].dna > dna, sim)
        };
        let (captor, fed, mut sim) = served_at(Vec2::new(1.75, 0.0));
        assert_eq!((captor, fed), (1, true));
        for _ in 0..60 {
            sim.step(1.0 / 60.0);
            assert!(sim.players[0].body.contains(sim.pickups[0].pos), "the meal must ride inside the body");
        }
        for _ in 0..180 {
            sim.step(1.0 / 60.0);
        }
        assert!(sim.pickups.iter().all(|k| k.captor == 0), "digestion must finish");

        let (captor, fed, sim) = served_at(Vec2::new(0.0, 0.9));
        assert_eq!((captor, fed), (0, false), "a flank is not a mouth");
        assert!(!sim.players[0].body.contains(sim.pickups[0].pos));
    }

    #[test]
    fn spike_bursts_prey_into_edible_pieces_and_a_wide_mouth_chews_big_prey_down() {
        let mut sim = alone();
        sim.primitives[0] = Primitive::spawn(PrimitiveSpecies::Photocyte, Vec2::new(5.0, 0.0), DepthLayer::Pelagic, 0.9);
        sim.set_player_input(1, PlayerInput { move_z: -1.0, ..Default::default() });
        let dna = sim.players[0].dna;
        for _ in 0..150 {
            sim.step(1.0 / 60.0);
        }
        assert!(sim.events.iter().any(|e| e.kind == EVENT_RUPTURE));
        assert!(sim.players[0].dna > dna, "the pieces must be edible");

        let mut sim = alone();
        sim.players[0].organs[0] = OrganSlot::new(OrganKind::Sucker, 1, 2.0);
        sim.players[0].refit_body();
        sim.primitives[0] = Primitive::spawn(PrimitiveSpecies::Photocyte, Vec2::new(2.1, 0.0), DepthLayer::Pelagic, 0.95);
        sim.set_player_input(1, PlayerInput { move_z: -0.5, ..Default::default() });
        for _ in 0..150 {
            sim.step(1.0 / 60.0);
        }
        let count = |kind: u8| sim.events.iter().filter(|e| e.kind == kind && e.param_b == 0.0).count();
        assert!(count(EVENT_BITE) >= 1 && count(EVENT_ENGULF) == 1, "bites {} engulfs {}", count(EVENT_BITE), count(EVENT_ENGULF));
    }

    #[test]
    fn opening_the_editor_against_a_rival_pushes_him_out_without_moving_time() {
        let mut sim = duel(OrganKind::Toxin);
        for (i, y) in [0.0, 1.8].into_iter().enumerate() {
            let p = &mut sim.players[i];
            (p.pos, p.vel, p.heading) = (Vec2::new(0.0, y), Vec2::ZERO, 0.0);
            p.regrow_body();
        }
        sim.players[1].vel = Vec2::new(3.0, 0.0);
        sim.players[0].dna = 500.0;
        assert!(sim.try_buy_organ(1, OrganKind::Armor, core::f32::consts::FRAC_PI_2));
        for _ in 0..120 {
            sim.settle(1, 1.0 / 60.0);
        }
        let (a, b) = (&sim.players[0].body, &sim.players[1].body);
        let gap = a.nodes.iter().map(|n| b.nearest_surface(n.pos).distance).fold(f32::MAX, f32::min);
        assert!(a.nodes.iter().all(|n| !b.contains(n.pos)) && gap > 0.12, "armor still overlaps the rival, gap {gap}");
        assert_eq!(sim.players[1].vel, Vec2::new(3.0, 0.0), "the rival must resume with the same momentum");
    }

    fn alone() -> WorldSim {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.pickups.clear();
        sim.primitives.iter_mut().for_each(|m| m.active = false);
        sim.obstacles.clear();
        sim
    }

    fn duel(second_weapon: OrganKind) -> WorldSim {
        let mut sim = WorldSim::new(12, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.add_player(2, false, 2);
        sim.pickups.clear();
        sim.primitives.iter_mut().for_each(|m| m.active = false);
        sim.obstacles.clear();
        sim.players[1].organs[0] = OrganSlot::new(second_weapon, 1, 0.0);
        for (i, x) in [-3.2, 3.2].into_iter().enumerate() {
            let p = &mut sim.players[i];
            p.pos = Vec2::new(x, 0.0);
            p.heading = if x < 0.0 { 0.0 } else { core::f32::consts::PI };
            p.grace = 0.0;
            p.regrow_body();
            p.recompute_derived();
            p.vel = Vec2::new(-x.signum() * 10.0, 0.0);
        }
        sim
    }

    fn arena() -> WorldSim {
        let mut sim = WorldSim::new(3, GameMode::Duel);
        sim.add_player(1, false, 1);
        sim.ensure_solo_rivals(5);
        sim
    }

    fn assert_opening(sim: &WorldSim, grace: f32) {
        assert_eq!(sim.players.len(), 2);
        for (p, (x, heading)) in sim.players.iter().zip([(-7.5, 0.0), (7.5, core::f32::consts::PI)]) {
            assert_eq!((p.pos, p.heading, p.y, p.vel), (Vec2::new(x, 0.0), heading, 0.0, Vec2::ZERO));
            assert!((p.body.com - p.pos).len() < 0.3, "the body must stand where the cell stands");
            assert_eq!((p.alive, p.hp, p.energy, p.dna), (true, p.max_hp, p.max_energy, 0.0));
            assert_eq!((p.grace, p.infancy, p.dash_cooldown), (grace, 0.0, 0.0));
            assert_eq!((p.charge, p.was_charging, p.dash_timer), (0.0, false, 0.0));
            let anatomy: Vec<_> = p.organs.iter().map(|o| (o.kind, o.level, o.angle_offset)).collect();
            assert_eq!(anatomy, [(OrganKind::Spike, 1, 0.0), (OrganKind::Flagellum, 1, core::f32::consts::PI)]);
        }
        assert_eq!(sim.obstacles.len(), DUEL_COVER.len());
        assert!(sim.obstacles.iter().all(|o| o.y == 0.0 && o.pos.y.abs() > o.radius + 2.0 && o.pos.len() + o.radius < DUEL_ARENA_RADIUS));
    }

    #[test]
    fn duel_opens_with_two_equal_cells_in_a_small_quiet_arena() {
        let mut sim = arena();
        assert_opening(&sim, DUEL_GRACE);
        assert_eq!(sim.players[1].skill, DUEL_SKILL);
        (sim.boss_timer, sim.happening_timer) = (0.0, 0.0);
        for _ in 0..600 {
            sim.step(1.0 / 60.0);
            assert_eq!((sim.arena_radius, sim.phase), (DUEL_ARENA_RADIUS, MatchPhase::Escalation));
        }
        assert!(sim.primitives.iter().all(|m| !m.active) && sim.happening.is_none());
        assert_eq!(sim.players.len(), 2, "no boss may come");
    }

    #[test]
    fn sudden_death_squeezes_a_stalled_duel_until_the_rematch() {
        let mut sim = WorldSim::new(3, GameMode::Duel);
        (1..=2).for_each(|peer| sim.add_player(peer, false, peer as u8));
        let stall = |sim: &mut WorldSim, seconds: usize| (0..seconds * 60).for_each(|_| sim.step(1.0 / 60.0));
        stall(&mut sim, 10);
        assert_eq!(sim.arena_radius, DUEL_ARENA_RADIUS);
        stall(&mut sim, 10);
        assert!((sim.arena_radius - 18.75).abs() < 0.05, "five seconds of squeeze leave {}", sim.arena_radius);
        stall(&mut sim, 20);
        assert_eq!((sim.arena_radius, sim.phase), (SUDDEN_DEATH_RADIUS, MatchPhase::Escalation));
        sim.reset_duel_round();
        assert_eq!((sim.time, sim.arena_radius), (0.0, DUEL_ARENA_RADIUS));
        stall(&mut sim, 10);
        assert_eq!(sim.arena_radius, DUEL_ARENA_RADIUS);
    }

    #[test]
    fn rematch_restores_the_opening_even_after_a_death() {
        let mut sim = arena();
        (0..300).for_each(|_| sim.step(1.0 / 60.0));
        let p = &mut sim.players[0];
        (p.hp, p.grace, p.dna, p.charge, p.was_charging, p.dash_timer) = (0.0, 0.0, 90.0, 1.0, true, 1.0);
        p.attach_or_upgrade_organ(OrganKind::Armor, 1.0);
        sim.players[1].kills = 3;
        sim.step(1.0 / 60.0);
        assert!(!sim.players[0].alive && !sim.pickups.is_empty() && !sim.waves.is_empty());
        let kills = sim.players[1].kills;
        sim.obstacles.pop();
        sim.reset_duel_round();
        assert_opening(&sim, REMATCH_GRACE);
        assert_eq!((sim.players[0].ledger.deaths, sim.players[1].kills, sim.players[1].skill), (1, kills, DUEL_SKILL));
        assert!(sim.pickups.is_empty() && sim.waves.is_empty() && sim.darts.is_empty() && sim.bombs.is_empty());
        (0..60).for_each(|_| sim.step(1.0 / 60.0));
        assert!(sim.players.iter().all(|p| p.alive));
    }

    fn bout(rival_is_ai: bool) -> WorldSim {
        let mut sim = WorldSim::new(8, GameMode::Duel);
        sim.add_player(1, false, 1);
        sim.add_player(-100, rival_is_ai, 2);
        sim
    }

    fn anatomy(p: &PlayerCell) -> Vec<(OrganKind, u8, f32)> {
        p.organs.iter().map(|o| (o.kind, o.level, o.angle_offset)).collect()
    }

    #[test]
    fn losing_a_round_offers_three_distinct_organs_and_restores_both_cells() {
        let mut sim = bout(true);
        assert_eq!(sim.bout_loadouts, [STARTER.to_vec(), STARTER.to_vec()]);
        for seed in 1..200 {
            sim.rng = Rng::new(seed);
            sim.reset_bout();
            (sim.players[0].hp, sim.players[0].alive) = (0.0, false);
            sim.finish_duel_round(1);
            assert_eq!((sim.bout_scores, sim.bout_draft_peer, sim.bout_winner), ([0, 1], 1, 0));
            let [a, b, c] = sim.bout_offer;
            assert!(a != b && b != c && a != c && sim.bout_offer.iter().all(|kind| BOUT_POOL.contains(kind)));
            assert_opening(&sim, REMATCH_GRACE);
        }
    }

    #[test]
    fn a_limb_makes_its_tools_more_likely_to_be_offered() {
        let mut sim = bout(true);
        let mut tools_offered = || (0..4000).map(|_| sim.roll_offer(0).iter().filter(|kind| LIMB_TOOLS.contains(kind)).count()).sum::<usize>();
        let armless = tools_offered();
        sim.bout_loadouts[0].push((OrganKind::Limb, 0.65));
        let armed = (0..4000).map(|_| sim.roll_offer(0).iter().filter(|kind| LIMB_TOOLS.contains(kind)).count()).sum::<usize>();
        assert!(armed > armless + 500 && armed < armless * 3 / 2, "{armless} tools without a limb, {armed} with one");
    }

    #[test]
    fn an_ai_loser_grafts_an_offered_organ_at_once_and_the_fourth_win_ends_the_bout() {
        for seed in 1..200 {
            let mut sim = bout(true);
            sim.rng = Rng::new(seed);
            for round in 1..BOUT_WINS {
                sim.finish_duel_round(-100);
                assert_eq!((sim.bout_scores, sim.bout_draft_peer, sim.bout_winner), ([round, 0], 0, 0));
                assert_eq!(sim.bout_loadouts[1].len(), STARTER.len() + round as usize);
                let (kind, at) = *sim.bout_loadouts[1].last().unwrap();
                assert!(sim.bout_offer.contains(&kind) && at.abs() <= if kind == OrganKind::Flagellum { 2.7 } else { 1.7 });
                let rival = &sim.players[1];
                assert_eq!(rival.organs.iter().map(|o| o.level as usize).sum::<usize>(), STARTER.len() + round as usize);
                assert_eq!((rival.alive, rival.hp, rival.energy), (true, rival.max_hp, rival.max_energy));
                assert_eq!(anatomy(&sim.players[0]), STARTER.map(|(kind, at)| (kind, 1, at)));
            }
            sim.players[1].alive = false;
            sim.finish_duel_round(-100);
            sim.finish_duel_round(-100);
            assert_eq!((sim.bout_scores, sim.bout_draft_peer, sim.bout_winner), ([BOUT_WINS, 0], 0, 1));
            assert!(!sim.players[1].alive, "the victory moment must stay on screen");
        }
    }

    #[test]
    fn an_ai_puts_a_needler_on_its_bare_limb() {
        let mut sim = bout(true);
        sim.bout_offer = [OrganKind::Needler; 3];
        sim.bout_loadouts[1].push((OrganKind::Limb, -0.65));
        assert_eq!(sim.pick_graft(1), (OrganKind::Needler, -0.65));
        sim.bout_loadouts[1].push((OrganKind::Needler, -0.65));
        assert_eq!(sim.pick_graft(1), (OrganKind::Needler, 0.48));
    }

    #[test]
    fn a_human_graft_survives_every_later_round_even_when_torn_off() {
        let mut sim = bout(false);
        sim.finish_duel_round(1);
        assert!(!sim.apply_bout_graft(-100, 0, 1.3) && !sim.apply_bout_graft(1, 3, 1.3), "only the loser picks, and only from the offer");
        assert_eq!((sim.bout_draft_peer, sim.bout_loadouts[0].len()), (1, 2));
        sim.bout_offer = [OrganKind::Limb, OrganKind::Shock, OrganKind::Armor];
        assert!(sim.apply_bout_graft(1, 1, 1.3 + core::f32::consts::TAU));
        assert_eq!(sim.bout_draft_peer, 0);
        assert!(!sim.apply_bout_graft(1, 0, 1.3), "one loss buys one organ");
        let grafted = anatomy(&sim.players[0]);
        assert_eq!((grafted.len(), grafted[2].0), (3, OrganKind::Shock));
        assert!((grafted[2].2 - 1.3).abs() < 1e-5);
        let p = &mut sim.players[0];
        assert_eq!((p.hp, p.energy), (p.max_hp, p.max_energy));
        p.organs.truncate(1);
        p.recompute_derived();
        sim.finish_duel_round(-100);
        assert_eq!((sim.bout_scores, sim.bout_draft_peer), ([1, 1], -100));
        assert_eq!(anatomy(&sim.players[0]), grafted);
    }

    #[test]
    fn reset_bout_forgets_scores_grafts_and_the_champion() {
        let mut sim = bout(true);
        sim.finish_duel_round(1);
        assert!(sim.apply_bout_graft(1, 0, 1.3));
        (0..BOUT_WINS).for_each(|_| sim.finish_duel_round(-100));
        assert_eq!(sim.bout_winner, 1);
        sim.reset_bout();
        assert_eq!((sim.bout_scores, sim.bout_draft_peer, sim.bout_winner), ([0, 0], 0, 0));
        assert_eq!(sim.bout_loadouts, [STARTER.to_vec(), STARTER.to_vec()]);
        assert_opening(&sim, REMATCH_GRACE);
    }

    #[test]
    fn a_round_without_two_seated_duelists_restarts_unscored() {
        let mut sim = bout(false);
        sim.add_player(3, false, 3);
        sim.finish_duel_round(3);
        assert_eq!((sim.bout_scores, sim.bout_draft_peer), ([0, 0], 0));
        sim.players.truncate(1);
        sim.players[0].alive = false;
        sim.finish_duel_round(1);
        assert_eq!((sim.bout_scores, sim.players[0].alive), ([0, 0], true));
    }

    fn wounded(loadout: &[(OrganKind, f32)], wound_at: f32) -> WorldSim {
        let mut sim = alone();
        let p = &mut sim.players[0];
        p.heading = 1.1;
        p.regrow_from(loadout);
        p.body.wound(wound_at, 1.0);
        sim.detach_unsupported_organs(0);
        sim
    }

    #[test]
    fn a_deep_wound_drops_only_the_organ_that_stood_on_it() {
        let loadout = [STARTER[0], STARTER[1], (OrganKind::Armor, 1.5)];
        let sim = wounded(&loadout, 1.5);
        let p = &sim.players[0];
        assert_eq!(anatomy(p), STARTER.map(|(kind, at)| (kind, 1, at)));
        assert!(p.body.wound_at(1.5) >= DETACH_WOUND, "losing the organ must not heal the hull");
        assert_eq!((p.hp, p.organ_power(OrganKind::Armor)), (p.max_hp, 0.0));
        assert!(sim.pickups.iter().map(|torn| (torn.kind, torn.organ_kind)).eq([(PickupKind::TornOrgan, OrganKind::Armor)]));
        let event = &sim.events[0];
        assert_eq!((sim.events.len(), event.kind, event.param_a), (1, EVENT_ORGAN_BREAK, OrganKind::Armor as u8 as f32));
        let out = Vec2::new(event.x, event.z) - p.pos;
        assert!(wrap_angle(out.angle() - 2.6).abs() < 0.3, "the organ must fly off where it stood");
    }

    #[test]
    fn a_shallow_wound_drops_nothing() {
        let mut sim = alone();
        sim.players[0].body.wound(0.0, DETACH_WOUND - 0.01);
        sim.detach_unsupported_organs(0);
        assert_eq!((sim.players[0].organs.len(), sim.pickups.len(), sim.events.len()), (2, 0, 0));
    }

    #[test]
    fn a_carried_organ_lives_and_falls_with_its_limb() {
        let loadout = [STARTER[0], STARTER[1], (OrganKind::Limb, 1.2), (OrganKind::Needler, 1.4)];
        let grown = wounded(&loadout, -1.5);
        assert_eq!(carrier(&grown.players[0].organs, 3), Some(2));
        let mut held = grown;
        held.players[0].body.wounds = [0.0; NODES];
        held.players[0].body.wound(1.55, 1.0);
        assert!(held.players[0].body.wound_at(1.4) >= DETACH_WOUND);
        held.detach_unsupported_organs(0);
        assert_eq!(held.players[0].organs.len(), 4, "the limb still holds the needler over the wound");
        let felled = wounded(&loadout, 1.05);
        assert!(felled.players[0].body.wound_at(1.4) < DETACH_WOUND);
        assert_eq!(anatomy(&felled.players[0]), STARTER.map(|(kind, at)| (kind, 1, at)));
        assert!(felled.players[0].limbs.is_empty());
        assert_eq!(felled.pickups.len(), 2);
    }

    #[test]
    fn a_cell_stripped_of_every_organ_keeps_simulating() {
        let mut sim = bout(true);
        for idx in 0..2 {
            sim.players[idx].body.wounds = [1.0; NODES];
            sim.detach_unsupported_organs(idx);
            assert!(sim.players[idx].organs.is_empty());
        }
        (0..300).for_each(|_| sim.step(1.0 / 60.0));
        assert!(sim.players.iter().all(|p| p.pos.x.is_finite() && p.hp.is_finite()));
    }

    #[test]
    fn a_graft_patches_the_deepest_crater_and_remembers_its_donor() {
        let mut cell = PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic);
        cell.body.wounds[6] = PATCH_THRESHOLD - 0.01;
        let shallow = cell.body.wounds;
        assert!(!cell.patch_deepest(7, 0.5));
        assert_eq!((cell.body.wounds, cell.patches.len()), (shallow, 0));

        (cell.body.wounds[0], cell.body.wounds[23], cell.body.wounds[12]) = (0.9, 0.5, 0.6);
        cell.wounds = [(-0.2, 0.5), (0.2, 0.03), (3.0, 0.5), (3.1, 0.01)].map(|(angle, severity)| Wound { angle, severity }).to_vec();
        cell.hp = 10.0;
        assert_eq!(cell.deepest_wound(), (0.0, 0.9));
        assert!(cell.patch_deepest(7, 0.5));
        assert!((cell.body.wounds[0] - 0.4).abs() < 1e-6);
        assert!((0.0..0.5).contains(&cell.body.wounds[23]), "the patch must reach across the seam");
        assert_eq!((cell.body.wounds[6], cell.body.wounds[12]), (shallow[6], 0.6));
        assert!(cell.wounds.iter().map(|w| (w.angle, w.severity)).eq([(-0.2, 0.5 * PATCHED_SEVERITY), (3.0, 0.5), (3.1, 0.01)]));
        assert!((cell.hp - cell.max_hp * (1.0 - 0.6 * PATCH_TOLL)).abs() < 1e-3);
        assert_eq!(cell.patches, [GraftPatch { angle: 0.0, size: PATCH_SIZE, donor_peer: 7 }]);

        cell.body.wounds[23] = 1.0;
        assert!(cell.patch_deepest(8, 1.0));
        assert_eq!(cell.patches, [GraftPatch { angle: node_mount(23), size: PATCH_SIZE, donor_peer: 8 }]);
    }

    #[test]
    fn a_cell_wears_only_its_latest_patches_and_sheds_them_on_respawn() {
        let mut cell = PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic);
        for donor in 0..=MAX_PATCHES {
            cell.body.wounds = [0.0; NODES];
            cell.body.wounds[donor * 4] = 1.0;
            assert!(cell.patch_deepest(donor as i32, 1.0));
        }
        assert!(cell.patches.iter().map(|patch| patch.donor_peer).eq(1..=MAX_PATCHES as i32));
        cell.held_graft = Some(HeldGraft { mount: 0.0, donor_peer: 2, amount: 0.5 });
        cell.respawn(Vec2::ZERO);
        assert_eq!((cell.patches.len(), cell.held_graft), (0, None));
    }

    #[test]
    fn workshop_moves_and_removes_organs_with_refund() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.add_player(1, false, 1);
        sim.players[0].dna = OrganKind::Armor.dna_cost();
        assert!(sim.try_buy_organ(1, OrganKind::Armor, -1.2));
        let armor_idx = sim.players[0].organs.iter().position(|o| o.kind == OrganKind::Armor).unwrap();
        assert!(sim.try_move_organ(1, armor_idx, 1.4));
        assert!((sim.players[0].organs[armor_idx].angle_offset - 1.4).abs() < 0.001);
        let dna_before = sim.players[0].dna;
        assert!(sim.try_remove_organ(1, armor_idx));
        assert!(sim.players[0].dna > dna_before);
        assert!(sim.players[0].organs.iter().all(|o| o.kind != OrganKind::Armor));
    }
}
