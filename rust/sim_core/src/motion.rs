use crate::ai;
use crate::body::{self, rotate, Actor, Drive, Latch, Strike, StrikeKind, PIERCE_SPEED};
use crate::combat::{Harm, WaveKind, LAYER_REACH};
use crate::genome::{Mutation, Synergy};
use crate::hit::{Blow, Origin, Verdict, LAST_BREATH};
use crate::terrain::MAT_VISCOSITY;
use crate::types::*;
use crate::world::*;

const TOXIN_ENERGY: f32 = 8.0;
const JET_ENERGY_RATE: f32 = 34.0;

const PUFFS_PER_BREATH: f32 = 4.0;
const MAX_PUFFS: usize = 250;
const PUFF_LIFETIME: f32 = 5.2;
const PUFF_DIFFUSION: f32 = 0.42;
const RISE_STIFFNESS: f32 = 26.0;
const RISE_DAMPING: f32 = 7.5;

const LIGHT_MASS: f32 = 2.26;
const BURDEN: f32 = 0.8;
const LEAST_VIGOR: f32 = 0.5;
const MOST_VIGOR: f32 = 1.06;
const SNARED_VIGOR: f32 = 0.85;
const SNARE_SECONDS: f32 = 0.6;

const CURSOR_DEADZONE: f32 = 0.6;
const CURSOR_FULL_STROKE: f32 = 3.5;
const TURNING_STROKE: f32 = 0.3;
const HOLD_BRAKE: f32 = 0.2;

const DASH_SPEED: f32 = 8.8;
const JET_SWIVEL: f32 = 1.3;
const DASH_REDIRECT: f32 = 0.6;
const DASH_ENERGY: f32 = 14.0;
const DASH_RELOAD: f32 = 1.15;
const CAVITATION_DAMAGE: f32 = 9.0;
const LUNGE_SPEED: f32 = 6.4;
pub(crate) const LUNGE_ENERGY: f32 = 16.0;
const LUNGE_RELOAD: f32 = 1.5;
const LUNGE_SECONDS: f32 = 0.35;
const LUNGE_STEER: f32 = 0.3;
const COIL_SECONDS: f32 = 0.22;
const COIL_HOLD: f32 = 0.45;
const COIL_SQUEEZE: f32 = 450.0;
const FEINT_REFUND: f32 = 0.7;
const FEINT_RELOAD: f32 = 0.25;
const AIM_DEADZONE: f32 = 0.25;
const WASD_DEADZONE: f32 = 0.15;
const FREE_REGEN: f32 = 22.0;
const HYDRO_SPEED: f32 = 34.0;
const HYDRO_ENERGY: f32 = 10.0;
const HYDRO_SECONDS: f32 = 0.23;
const HYDRO_RELOAD: f32 = 0.72;
const BURST_FADE: f32 = 0.28;
const BURST_VISCOSITY: f32 = 0.25;
const BURST_WAKE: f32 = 9.0;
const CHARGE_SECONDS: f32 = 0.56;
const CHARGE_HOLD_RATE: f32 = 6.0;
const CHARGE_LOCK_AT: f32 = 0.35;
const CHARGE_STEER_FLOOR: f32 = 0.06;
const FLANK_MOUNT: f32 = 0.20;
const WHIP_ARC: f32 = 0.08;
const WHIP_STEER: f32 = 2.6;
const WHIP_PATIENCE: f32 = 0.55;
const STRIKE_ENERGY: f32 = 7.0;
const STRIKE_ENERGY_PER_CHARGE: f32 = 9.0;
const STRIKE_SPEED: f32 = 16.0;
const STRIKE_SPEED_PER_CHARGE: f32 = 12.5;
const STRIKE_SECONDS: f32 = 0.14;
const STRIKE_SECONDS_PER_CHARGE: f32 = 0.16;
const STRIKE_RECOVERY: f32 = 0.36;
const STRIKE_RECOVERY_PER_CHARGE: f32 = 0.22;
const STRIKE_FOLLOW_THROUGH: f32 = 0.18;
const JAB_CHARGE: f32 = 0.17;
const LIGHT_CHARGE: f32 = 0.25;
const JAB_HEFT: f32 = 1.25;
const FULL_HEFT: f32 = 2.30;
const OVERSHOOT_HEFT: f32 = 0.75;
const DASH_GRAZE_HEFT: f32 = 0.45;
const BITE_STRIKE_PACE: f32 = 0.82;
const BITE_STRIKE_SPAN: f32 = 0.85;
const HIT_RELOAD: f32 = 0.18;
const INTERRUPTIBLE_CHARGE: f32 = 0.05;
const INTERRUPT_BONUS: f32 = 1.45;
const INTERRUPT_STUN: f32 = 0.35;
const BREAKTHROUGH_LEAD: f32 = 0.30;
const BREAKTHROUGH_CHIP: f32 = 0.55;
const BREAKTHROUGH_STUN: f32 = 0.30;
const BREAKTHROUGH_CARRY: f32 = 0.5;
const FOAMING_CHARGE: f32 = 0.5;
const STRIKE_STEER: f32 = 0.04;
const OVERSHOOT_STEER: f32 = 0.35;
const OVERSHOOT_WISH: f32 = 0.45;
const SURGE_SECONDS: f32 = 0.85;
const BLEED_SHARE: f32 = 0.35;
const BLEED_RATE: f32 = 0.35;
const BLEED_CARVE: f32 = 0.35;
const BLEEDING_WOUND: f32 = 0.05;
const DEEPEST_BLEED: f32 = 0.80;
const TWIN_SCREW_PUSH: f32 = 4.8;
const SURGE_PUSH: f32 = 19.0;
const SURGE_ENERGY: f32 = 22.0;
const SURGE_RELOAD: f32 = 2.7;
const RAM_DAMAGE: f32 = 2.6;
const CLASH_PARTING: f32 = 6.0;
const CLASH_PER_SPEED: f32 = 0.35;
const HEAVY_SPEED: f32 = 9.5;
const TORPEDO_SPEED: f32 = 19.0;
const CLEAN_CUT: f32 = 0.2;
const BITE_SPEED: f32 = 4.4;
const MAX_HEFT: f32 = 1.6;
const NIBBLE_HEFT: f32 = 0.70;
const NAPE: f32 = -0.4;
const NAPE_HEFT: f32 = 1.00;
const BACK_BONUS: f32 = 0.50;
const CLINCH_SECONDS: f32 = 0.6;
const FREE_CLINCH_SECONDS: f32 = 0.18;
const CLINCH_FORGETS: f32 = 0.25;
const CHASE_SPEED: f32 = 3.2;
const RECOIL: f32 = 20.0;
const WARY: f32 = 0.35;
const FREE_WARY: f32 = 0.10;
const KNOCK: f32 = 2.4;
const KNOCK_PER_HEFT: f32 = 3.2;
const REBUFF: f32 = 23.0;
const REBUFF_STUN: f32 = 0.3;
const REBUFF_HEFT: f32 = 0.5;
const SOLID_HIT: f32 = 16.0;
const FLESH_PER_DAMAGE: f32 = 0.22;
const DEATH_SCRAPS: usize = 2;
const SCRAP_VALUE: f32 = 8.0;
const ROYAL_SCRAPS: usize = 4;
const ROYAL_SCRAP_VALUE: f32 = 10.0;
const TROPHY_VALUE: f32 = 9.0;
const JAW_GRIP: f32 = 0.65;
const JAW_FORCE: f32 = 1.15;
const LATCH_SECONDS: f32 = 0.35;
const LATCH_HOLD: f32 = 0.35;
const LATCH_DRAW: f32 = 6.0;
const JAW_DEPTH: f32 = 0.4;
const BODY_GRIP: f32 = 0.93;
const HELD_GRIP: f32 = 0.92;
const HELD_HEAVY_SPEED: f32 = 14.0;
const HELD_NIBBLE_HEFT: f32 = 0.70;
const HELD_RECOIL: f32 = 0.35;
const WHIP: f32 = 0.5;
const RAM_SECONDS: f32 = 0.6;
const RAM_SPEED: f32 = 5.0;
const RAM_ENERGY: f32 = 10.0;
const RAM_STOP: f32 = 0.6;
const FANG_SECONDS: f32 = 3.0;
const COCOON_KNIT: f32 = 1.0;
const COCOON_CALM: f32 = 3.0;
const MAX_OWN_PUFFS: usize = 60;
const CLOUD_DOSE: f32 = 30.0;
const CLOUD_LEAST_DOSE: f32 = 6.5;
const PUFF_ARMING: f32 = 0.35;
const ACID_CARVE: f32 = 0.01;
const ACID_SOAK_SECONDS: f32 = 3.5;
const OPEN_WOUND: f32 = 0.15;
const NECROSIS: f32 = 2.2;
const DISSOLVED: f32 = 0.98;
const RIM_DRAIN: f32 = 14.0;
const RIM_CARVE: f32 = 0.45;
const TORN_ORGAN_VALUE: f32 = 7.0;
const RESPAWN_SECONDS: f32 = 4.0;
const REMATCH_SECONDS: f32 = 1.8;
const THORNS: f32 = 0.22;
const SHORES: usize = 8;
const FLARE_SPEED: f32 = 1.5;
const FLARE_DRAG: f32 = 2.2;

impl PlayerCell {
    pub fn vigor(&self) -> f32 {
        let unburdened = (LIGHT_MASS / self.body.mass).powf(BURDEN).clamp(LEAST_VIGOR, MOST_VIGOR);
        unburdened * if self.snared > 0.0 { SNARED_VIGOR } else { 1.0 }
    }

    pub(crate) fn snare(&mut self) {
        if self.snared == 0.0 {
            self.shove(self.vel * (self.body.mass * (SNARED_VIGOR - 1.0)));
        }
        self.snared = SNARE_SECONDS;
    }

    pub fn stroke_toward(&self, cursor: Vec2, holding: bool) -> Vec2 {
        let gap = cursor - self.pos;
        let beyond = gap.len() - CURSOR_DEADZONE;
        let helm = ai::steer(self.heading, self.ang_vel, gap.angle()) * (beyond / CURSOR_DEADZONE).clamp(0.0, 1.0);
        let ahead = Vec2::from_angle(self.heading);
        if holding {
            return Vec2::new(helm, if self.vel.dot(ahead) > FLARE_SPEED { HOLD_BRAKE } else { 0.0 });
        }
        let ramp = (beyond / (CURSOR_FULL_STROKE - CURSOR_DEADZONE)).clamp(0.0, 1.0);
        let aligned = (TURNING_STROKE + (1.0 - TURNING_STROKE) * ahead.dot(gap.normalized())).max(TURNING_STROKE * 0.5);
        Vec2::new(helm, -ramp * ramp * (3.0 - 2.0 * ramp) * aligned)
    }

    fn aim_gap(&self) -> Vec2 {
        Vec2::new(self.input.aim_x, self.input.aim_z) - self.pos
    }

    fn wasd(&self) -> Vec2 {
        Vec2::new(self.input.move_x, self.input.move_z)
    }

    fn aim_course(&self) -> Vec2 {
        let gap = self.aim_gap();
        if gap.len() > AIM_DEADZONE { gap.normalized() } else { Vec2::from_angle(self.heading) }
    }

    fn dash_course(&self) -> Vec2 {
        let wasd = self.wasd();
        if wasd.len() > WASD_DEADZONE { wasd.normalized() } else { self.aim_course() }
    }

    pub(crate) fn strike_blade(&self) -> Option<usize> {
        let aim = self.aim_course();
        let along = |slot: usize| self.socket(slot).out.dot(aim);
        (0..self.organs.len())
            .filter(|&slot| self.organs[slot].kind.is_blade() && !self.on_limb(slot))
            .max_by(|&a, &b| along(a).total_cmp(&along(b)))
    }

    fn sap(&mut self, lost: f32) {
        self.hp = self.hp.min((self.hp - lost).max(LAST_BREATH));
    }

    fn coiled_flank(&self) -> Option<f32> {
        let slot = self.strike_blade().filter(|_| self.charge > 0.0)?;
        (self.organs[slot].angle_offset.abs() > FLANK_MOUNT).then(|| self.socket(slot).out.angle())
    }

    fn whipping(&self) -> bool {
        let gap = self.aim_gap();
        gap.len() > AIM_DEADZONE && self.coiled_flank().is_some_and(|flank| wrap_angle(gap.angle() - flank).abs() > WHIP_ARC)
    }

    fn free_steer(&self) -> f32 {
        let gap = self.aim_gap();
        let bearing = self.coiled_flank().unwrap_or(self.heading);
        let turn = if gap.len() > AIM_DEADZONE { ai::steer(bearing, self.ang_vel, gap.angle()) } else { 0.0 };
        turn * if self.lunge > 0.0 { STRIKE_STEER } else if self.overshooting() { OVERSHOOT_STEER } else if self.whipping() { WHIP_STEER } else { 1.0 - (1.0 - CHARGE_STEER_FLOOR) * (self.charge / CHARGE_LOCK_AT).clamp(0.0, 1.0) }
    }

    fn bursting(&self) -> bool {
        self.input.free_move && (self.dash_timer > 0.0 || self.lunge > 0.0)
    }

    fn overshooting(&self) -> bool {
        self.input.free_move && self.lunge == 0.0 && self.ramming > 0.0
    }

    fn free_wish(&self) -> Vec2 {
        if self.bursting() { Vec2::ZERO } else { self.wasd().clamp_len(1.0) * if self.overshooting() { OVERSHOOT_WISH } else { 1.0 } }
    }

    fn striking(&self) -> bool {
        self.lunge > 0.0 && self.burst_speed > 0.0
    }

    fn commitment(&self) -> f32 {
        if self.striking() { self.strike_charge } else { 0.0 }
    }

    fn strike_heft(&self) -> f32 {
        let beyond_jab = ((self.strike_charge - LIGHT_CHARGE) / (1.0 - LIGHT_CHARGE)).max(0.0);
        let swing = JAB_HEFT + (FULL_HEFT - JAB_HEFT) * beyond_jab;
        if self.lunge > 0.0 {
            swing
        } else if self.overshooting() {
            swing * OVERSHOOT_HEFT
        } else if self.dash_timer > 0.0 {
            DASH_GRAZE_HEFT
        } else {
            0.0
        }
    }

    fn burst_left(&self) -> f32 {
        if self.dash_timer > 0.0 { self.dash_timer / HYDRO_SECONDS } else { self.lunge / strike_seconds(self.strike_charge) }
    }

    fn burst_velocity(&self) -> Vec2 {
        let spent = 1.0 - self.burst_left();
        self.burst_dir * (self.burst_speed * (1.0 - BURST_FADE * spent * spent * (3.0 - 2.0 * spent)) * self.vigor())
    }

    fn foams(&self) -> bool {
        self.dash_timer > 0.0 || self.commitment() > FOAMING_CHARGE
    }

    fn end_burst(&mut self) {
        (self.lunge, self.dash_timer, self.burst_speed, self.strike_charge, self.ramming) = (0.0, 0.0, 0.0, 0.0, 0.0);
    }

    fn whiff(&mut self) {
        (self.recovery, self.burst_speed) = (0.0, 0.0);
    }

    fn connect(&mut self) {
        self.end_burst();
        (self.lunge_cooldown, self.recovery) = (HIT_RELOAD, 0.0);
    }

    fn crash_into(&mut self, foe: Vec2) {
        if self.input.free_move && (self.lunge > 0.0 || self.burst_dir.dot(foe - self.pos) > 0.0) {
            self.end_burst();
        }
    }

    fn drop_charge(&mut self) {
        if self.charge > 0.0 {
            (self.charge, self.was_charging) = (0.0, true);
        }
    }
}

fn strike_seconds(charge: f32) -> f32 {
    STRIKE_SECONDS + STRIKE_SECONDS_PER_CHARGE * charge
}

impl SporeBomb {
    fn puff(owner_peer: i32, pos: Vec2, y: f32, vel: Vec2, level: f32) -> Self {
        Self {
            active: true,
            owner_peer,
            pos,
            y: y + (vel.x * 0.37).sin() * 0.25,
            vel,
            radius: 0.34,
            max_radius: 1.5 + level * 0.22,
            damage: (11.4 + level * 4.2) / PUFFS_PER_BREATH * 1.05,
            ttl: PUFF_LIFETIME,
            max_ttl: PUFF_LIFETIME,
        }
    }
}

impl WorldSim {
    pub(crate) fn step_abilities(&mut self, dt: f32) {
        if self.mode == GameMode::Duel && (self.bout_draft_peer != 0 || self.bout_winner != 0) {
            return;
        }
        let mut births = Vec::new();
        self.players.retain(|p| p.alive || p.boss.is_none() || p.respawn_timer > 0.0);
        for idx in self.turns() {
            let arena_radius = self.arena_radius;
            let p = &mut self.players[idx];
            if !p.alive {
                p.respawn_timer -= dt;
                if self.mode == GameMode::Duel && p.respawn_timer <= 0.0 {
                    let loser = p.peer_id;
                    self.finish_duel_round(loser);
                    return;
                }
                if p.boss.is_none() && p.respawn_timer <= 0.0 && self.phase != MatchPhase::DryingPuddle {
                    let a = self.rng.range(0.0, core::f32::consts::TAU);
                    let at = self.quietest_shore(a, arena_radius * 0.55);
                    let p = &mut self.players[idx];
                    if self.mode == GameMode::Ffa {
                        p.organs = PlayerCell::new(p.peer_id, p.is_ai, p.team, at, p.depth).organs;
                        p.recompute_derived();
                    }
                    p.respawn(at);
                }
                continue;
            }
            let coil = p.lunge.min(0.0);
            let (striking, overshooting) = (p.striking(), p.overshooting());
            p.tick_timers(dt);
            p.lunge += coil;
            if striking && p.lunge == 0.0 {
                p.whiff();
            }
            if overshooting && p.ramming == 0.0 {
                p.end_burst();
            }

            if !p.input.free_move && p.input.chirp && p.chirp_timer <= 0.0 {
                p.chirp_timer = 1.2;
                self.events.push(SimEvent::at(EVENT_CHIRP, p.pos, p.y, p.peer_id as f32, 1.0));
            }
            p.cocoon_active = p.input.cocoon;
            self.fester(idx, dt);
            let p = &mut self.players[idx];
            if p.cocoon_active {
                p.cocoon_timer = if p.aggro_timer > COCOON_CALM { 0.0 } else { p.cocoon_timer + dt };
                if p.cocoon_timer > COCOON_KNIT {
                    p.mend(dt * 10.0);
                }
                continue;
            }
            p.cocoon_timer = 0.0;

            self.photosynthesize(idx, dt);
            self.thrust(idx, dt);
            self.try_parry(idx);
            self.step_charge_lunge(idx, dt);
            self.ride_burst(idx);
            self.catch_blades(idx);
            self.step_inhale(idx, dt);
            self.try_darts(idx);

            let p = &mut self.players[idx];
            if p.input.toxin_bomb && p.stun <= 0.0 && p.bomb_cooldown <= 0.0 {
                let mut glands: Vec<usize> = (0..p.organs.len()).filter(|&i| p.organs[i].kind == OrganKind::Toxin).collect();
                glands.sort_by(|&a, &b| p.organs[b].power().total_cmp(&p.organs[a].power()));
                glands.truncate((p.energy / TOXIN_ENERGY) as usize);
                if let Some(&strongest) = glands.first() {
                    p.bomb_cooldown = (0.44 - (p.organs[strongest].power() - 1.0) * 0.04).max(0.24) / PUFFS_PER_BREATH;
                }
                p.energy -= TOXIN_ENERGY * glands.len() as f32;
                p.wear(OrganKind::Toxin, 0.0012);
                for slot in glands {
                    let p = &self.players[idx];
                    let socket = p.socket(slot);
                    let nozzle = socket.at + socket.out * (0.55 * p.body.scale);
                    let level = p.organs[slot].power();
                    self.fluid.push(nozzle, socket.out * (1.6 / PUFFS_PER_BREATH));
                    let spread = Vec2::new(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0));
                    let gush = self.rng.range(4.0, 9.5);
                    self.puff(idx, nozzle + spread * 0.12, socket.vel + socket.out * gush + spread * 1.5, level);
                }
            }

            let p = &mut self.players[idx];
            if p.input.mitosis && p.mitosis_cooldown <= 0.0 && p.dna >= 28.0 {
                p.dna -= 28.0;
                p.mitosis_cooldown = 4.5;
                births.push(idx);
            }
        }
        let overflow = self.bombs.len().saturating_sub(MAX_PUFFS);
        self.bombs.drain(..overflow);

        for idx in self.turns() {
            if core::mem::take(&mut self.players[idx].input.tether_toggle) && self.players[idx].alive {
                self.toggle_tongues(idx);
            }
        }
        for idx in self.turns() {
            if self.players[idx].alive {
                self.try_shock(idx);
            }
        }
        for idx in births {
            self.divide(idx);
        }
    }

    fn quietest_shore(&self, turn: f32, distance: f32) -> Vec2 {
        let shores = (0..SHORES).map(|k| Vec2::from_angle(turn + k as f32 * core::f32::consts::TAU / SHORES as f32) * distance);
        let company = |at: &Vec2| self.players.iter().filter(|p| p.alive).map(|p| (p.pos - *at).len()).fold(f32::MAX, f32::min);
        shores.max_by(|a, b| company(a).total_cmp(&company(b))).unwrap()
    }

    pub fn are_friends(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.players[a], &self.players[b]);
        (self.mode == GameMode::Teams && a.team == b.team)
            || (self.mode == GameMode::Coop && !a.is_ai && !b.is_ai)
    }

    pub(crate) fn puff(&mut self, idx: usize, pos: Vec2, vel: Vec2, level: f32) {
        let p = &self.players[idx];
        if self.bombs.iter().filter(|b| b.owner_peer == p.peer_id).count() >= MAX_OWN_PUFFS {
            let oldest = self.bombs.iter().position(|b| b.owner_peer == p.peer_id).unwrap();
            self.bombs.remove(oldest);
        }
        self.bombs.push(SporeBomb::puff(p.peer_id, pos, p.y, vel, level));
    }

    fn photosynthesize(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        let light = match p.depth {
            DepthLayer::Surface => 1.0,
            _ if p.mutated(Mutation::DeepRoots) => 1.0,
            DepthLayer::Pelagic => 0.6,
            DepthLayer::Abyss => 0.2,
        };
        let sugar = p.organ_power(OrganKind::Plastid) * light;
        p.wear(OrganKind::Plastid, 0.008 * dt);
        p.energy = (p.energy + sugar * 6.0 * dt).min(p.max_energy);
        p.mend(sugar * 1.1 * dt);
        p.dna += sugar * 0.12 * dt;
        let mending = if p.mutated(Mutation::Keratin) { 0.05 } else { 0.0 } + if p.wired(Synergy::Regrowth) { 0.04 * light } else { 0.0 };
        for o in p.organs.iter_mut().filter(|o| o.kind == OrganKind::Armor) {
            o.hp = (o.hp + o.max_hp * mending * dt).min(o.max_hp);
        }
    }

    fn fester(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        p.venom = (p.venom - dt).max(0.0);
        let (venom, source, bite) = (p.venom, p.venom_peer, p.venom_bite);
        if let (true, Some(biter)) = (venom > 0.0, self.players.iter().position(|q| q.peer_id == source)) {
            self.harm(idx, biter, bite * dt, Harm::Venom);
        }
        let p = &mut self.players[idx];
        let lost = (p.bleeding * BLEED_RATE).max(1.0).min(p.bleeding / dt) * dt;
        p.bleeding -= lost;
        p.sap(lost);
        let worst = (0..body::NODES).max_by(|&a, &b| p.body.wounds[a].total_cmp(&p.body.wounds[b])).unwrap();
        let depth = p.body.wounds[worst];
        if lost > 0.0 && depth > BLEEDING_WOUND && depth < DEEPEST_BLEED {
            p.body.wound(body::node_mount(worst), (lost / p.max_hp * BLEED_CARVE).min(DEEPEST_BLEED - depth));
        }
        let peer = p.last_attacker_peer;
        p.ledger.taken += lost;
        if let Some(a) = self.players.iter_mut().find(|a| a.peer_id == peer) {
            a.ledger.dealt[Harm::Pierce as usize] += lost;
        }
    }

    fn ride_burst(&mut self, idx: usize) {
        let p = &mut self.players[idx];
        if !p.bursting() {
            return;
        }
        if p.stun > 0.0 {
            return p.end_burst();
        }
        let course = p.burst_dir;
        p.shove((p.burst_velocity() - p.vel) * p.body.mass);
        self.fluid.push(p.pos - course * 0.8, course * -BURST_WAKE);
        if self.tick % 2 == 0 && p.foams() {
            self.events.push(SimEvent::at(EVENT_JET_BURST, p.pos, p.y, p.peer_id as f32, 1.0));
        }
    }

    fn launch(&mut self, idx: usize, course: Vec2, speed: f32, charge: f32) {
        let p = &mut self.players[idx];
        (p.burst_dir, p.burst_speed, p.strike_charge) = (course, speed, charge);
        p.aggro_timer = p.aggro_timer.min(4.0);
        self.events.push(SimEvent::at(EVENT_DASH, p.pos, p.y, (-course).angle(), p.peer_id as f32));
    }

    fn hydro_dash(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        let pressed = p.input.jet && !p.was_jetting;
        p.was_jetting = p.input.jet;
        p.thrusters = 0;
        if p.charge < 1.0 {
            p.energy = (p.energy + FREE_REGEN * dt).min(p.max_energy);
        }
        if pressed && p.stun <= 0.0 && p.dash_cooldown <= 0.0 && p.energy >= HYDRO_ENERGY {
            p.drop_charge();
            p.energy -= HYDRO_ENERGY;
            (p.lunge, p.ramming) = (0.0, 0.0);
            (p.dash_timer, p.dash_cooldown) = (HYDRO_SECONDS, HYDRO_RELOAD);
            let course = p.dash_course();
            self.launch(idx, course, HYDRO_SPEED, 0.0);
        }
    }

    fn step_charge_lunge(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        if !p.input.free_move {
            return;
        }
        if p.strike_blade().is_none() {
            return p.drop_charge();
        }
        if p.stun > 0.0 || p.parry > 0.0 {
            p.drop_charge();
        }
        let exhausted = p.charge >= 1.0 && p.energy < STRIKE_ENERGY;
        let released = p.charge > 0.0 && (p.was_charging || !p.input.shock);
        let lined_up = p.charge >= WHIP_PATIENCE || !p.whipping();
        if p.charge >= JAB_CHARGE && (released && lined_up || exhausted) {
            self.charge_strike(idx);
            self.players[idx].was_charging = !released;
        } else if released {
            p.was_charging = true;
        }
        let p = &mut self.players[idx];
        if !p.input.shock && p.charge == 0.0 {
            p.was_charging = false;
            return;
        }
        let busy = p.stun > 0.0 || p.lunge_cooldown > 0.0 || p.dash_timer > 0.0 || p.parry > 0.0;
        if p.was_charging && p.charge == 0.0 || busy || p.energy < STRIKE_ENERGY {
            return;
        }
        if p.charge >= 1.0 {
            p.energy -= CHARGE_HOLD_RATE * dt;
        }
        p.charge = (p.charge + dt / CHARGE_SECONDS).min(1.0);
    }

    fn charge_strike(&mut self, idx: usize) {
        let p = &mut self.players[idx];
        let Some(slot) = p.strike_blade() else { return p.drop_charge() };
        let course = p.socket(slot).out;
        let (pace, span) = if p.organs[slot].kind == OrganKind::Mandible { (BITE_STRIKE_PACE, BITE_STRIKE_SPAN) } else { (1.0, 1.0) };
        let charge = p.charge;
        p.drop_charge();
        p.energy -= (STRIKE_ENERGY + STRIKE_ENERGY_PER_CHARGE * charge).min(p.energy);
        p.lunge = strike_seconds(charge) * span;
        p.ramming = p.lunge + STRIKE_FOLLOW_THROUGH;
        p.lunge_cooldown = p.lunge + STRIKE_RECOVERY + STRIKE_RECOVERY_PER_CHARGE * charge;
        self.launch(idx, course, (STRIKE_SPEED + STRIKE_SPEED_PER_CHARGE * charge) * pace, charge);
    }

    fn thrust(&mut self, idx: usize, dt: f32) {
        if self.players[idx].input.free_move {
            return self.hydro_dash(idx, dt);
        }
        let tick = self.tick;
        let p = &mut self.players[idx];
        let pressed = p.input.jet && !p.was_jetting;
        p.was_jetting = p.input.jet;
        let jets: Vec<usize> = (0..p.organs.len()).filter(|&i| p.organs[i].kind == OrganKind::Jet).collect();
        let push_of = |p: &PlayerCell, slot: usize| -p.socket(slot).out;
        p.thrusters = 0;
        let wanted = rotate(Vec2::new(-p.input.move_z, p.input.move_x), p.heading);
        let steered = wanted.len() > 0.3;
        if p.input.jet {
            let aligned: Vec<usize> = jets.iter().copied().filter(|&s| steered && push_of(p, s).dot(wanted.normalized()) > 0.5).collect();
            let chosen = if aligned.is_empty() { &jets } else { &aligned };
            p.thrusters = chosen.iter().fold(0, |mask, slot| mask | 1 << slot);
        }
        let chosen: Vec<usize> = jets.into_iter().filter(|slot| p.thrusters & 1 << slot != 0).collect();

        if pressed && p.stun <= 0.0 && p.dash_cooldown <= 0.0 {
            if !chosen.is_empty() && p.energy >= DASH_ENERGY {
                let vectored = |push: Vec2| if steered { rotate(push, wrap_angle(wanted.angle() - push.angle()).clamp(-JET_SWIVEL, JET_SWIVEL)) } else { push };
                let heave: Vec2 = chosen.iter().fold(Vec2::ZERO, |sum, &slot| sum + vectored(push_of(p, slot)) * p.organs[slot].potency());
                let along = heave.normalized();
                let drift = p.vel - along * p.vel.dot(along);
                let nozzle = p.socket(chosen[0]);
                p.energy -= DASH_ENERGY;
                p.dash_cooldown = DASH_RELOAD;
                p.ramming = RAM_SECONDS;
                p.wear(OrganKind::Jet, 0.015);
                p.shove((heave.clamp_len(1.45) * DASH_SPEED - drift * DASH_REDIRECT) * p.body.mass);
                self.fluid.push(nozzle.at + nozzle.out, along * -9.0);
                self.events.push(SimEvent::at(EVENT_DASH, nozzle.at, p.y, (along * -1.0).angle(), p.peer_id as f32));
                if p.mutated(Mutation::Cavitation) {
                    let (at, y) = (p.pos + nozzle.out * 1.5, p.y);
                    self.shockwave(Some(idx), at, y, 3.4, CAVITATION_DAMAGE, 5.0, Harm::Blast);
                    self.wave(WaveKind::Blast, at, y, 3.4);
                }
            } else if p.wired(Synergy::Surge) && p.energy >= SURGE_ENERGY {
                p.energy -= SURGE_ENERGY;
                p.surge = SURGE_SECONDS;
                p.dash_cooldown = SURGE_RELOAD;
                self.events.push(SimEvent::at(EVENT_DASH, p.pos, p.y, p.heading + core::f32::consts::PI, p.peer_id as f32));
            } else if p.energy >= LUNGE_ENERGY && p.organs.iter().any(|o| o.kind == OrganKind::Flagellum) {
                p.energy -= LUNGE_ENERGY;
                p.lunge = -(COIL_SECONDS + COIL_HOLD);
            }
        }
        self.uncoil(idx, dt);
        let p = &mut self.players[idx];
        if p.stun <= 0.0 {
            let sprint = if p.surge > 0.0 { SURGE_PUSH } else { 0.0 };
            let screw = if p.mutated(Mutation::TwinScrew) && p.organ_power(OrganKind::Flagellum) > 0.0 { TWIN_SCREW_PUSH * -p.input.move_z.min(0.0) } else { 0.0 };
            if sprint + screw > 0.0 {
                p.shove(Vec2::from_angle(p.heading) * (p.body.mass * (sprint + screw) * dt));
            }
        }
        if p.jetting() {
            for slot in chosen.into_iter().filter(|&slot| p.on_limb(slot)).collect::<Vec<_>>() {
                p.shove(push_of(p, slot) * (p.organs[slot].thrust() * dt));
            }
            p.energy = (p.energy - JET_ENERGY_RATE * dt).max(0.0);
            p.ramming = p.ramming.max(2.0 * dt);
            p.wear(OrganKind::Jet, 0.01 * dt);
            if tick % 4 == 0 {
                self.events.push(SimEvent::at(EVENT_JET_BURST, p.pos, p.y, p.peer_id as f32, 1.0));
            }
        } else {
            p.energy = (p.energy + (18.0 + p.organ_power(OrganKind::Flagellum) * 2.4) * dt).min(p.max_energy);
        }
    }

    fn uncoil(&mut self, idx: usize, dt: f32) {
        let p = &mut self.players[idx];
        if p.lunge >= 0.0 {
            return;
        }
        let loaded = p.lunge >= -COIL_HOLD;
        let tail = p.organs.iter().position(|o| o.kind == OrganKind::Flagellum);
        let Some(tail) = tail.filter(|_| p.stun <= 0.0 && (loaded || p.input.jet)) else {
            p.lunge = 0.0;
            p.energy = (p.energy + LUNGE_ENERGY * FEINT_REFUND).min(p.max_energy);
            p.dash_cooldown = FEINT_RELOAD;
            return;
        };
        let ahead = Vec2::from_angle(p.heading);
        p.lunge = (p.lunge + dt).min(0.0);
        let holding = p.input.jet && p.input.move_z >= 0.0;
        if p.lunge < 0.0 && (holding || !loaded) {
            let squeeze = ahead * (p.body.mass * COIL_SQUEEZE * dt);
            p.body.apply_impulse_at_mount(0.0, squeeze * -1.0);
            p.body.apply_impulse_at_mount(core::f32::consts::PI, squeeze);
            return;
        }
        let kick = 0.9 + 0.1 * p.organ_power(OrganKind::Flagellum).min(4.0);
        let root = p.socket(tail);
        p.dash_cooldown = LUNGE_RELOAD;
        p.lunge = LUNGE_SECONDS;
        p.shove(ahead * (p.body.mass * LUNGE_SPEED * kick));
        self.fluid.push(root.at + root.out, root.out * 7.0);
        self.events.push(SimEvent::at(EVENT_DASH, p.pos, p.y, p.heading + core::f32::consts::PI, p.peer_id as f32));
    }

    fn divide(&mut self, idx: usize) {
        let p = &self.players[idx];
        let (peer, pos, y, depth, heading, vel) = (p.peer_id, p.pos, p.y, p.depth, p.heading, p.vel);
        let mut sides = [1.4, -1.4].into_iter();
        for m in self.primitives.iter_mut().filter(|m| !m.active) {
            let Some(side) = sides.next() else { break };
            let out = Vec2::from_angle(heading + side);
            *m = Primitive::spawn(PrimitiveSpecies::PlayerClone, pos + out * 2.2, depth, 0.78);
            m.owner_peer = peer;
            m.y = y;
            m.vel = vel + out * 6.0;
            m.heading = heading;
            m.hp = 35.0;
        }
        self.events.push(SimEvent::at(EVENT_MITOSIS, pos, y, peer as f32, 2.0));
    }

    fn hold_latches(&mut self, dt: f32) {
        for idx in self.turns() {
            let Some(mut latch) = self.players[idx].body.latch.take() else { continue };
            latch.left -= dt;
            let me = &self.players[idx];
            let prey = self.players.iter().position(|p| p.peer_id == latch.peer && p.alive && (p.y - me.y).abs() < LAYER_REACH);
            let Some(prey) = prey.filter(|_| me.alive && me.stun <= 0.0 && latch.left > 0.0) else { continue };
            let v = &self.players[prey];
            let (jaw, wound) = (me.body.mount_point(latch.jaw), v.body.mount_point(latch.wound));
            let reach = me.body.mount_dir(latch.jaw) * (JAW_DEPTH * me.body.scale);
            let slip = v.body.point_velocity(wound) - me.body.point_velocity(jaw) + (wound - jaw - reach) * LATCH_DRAW;
            let axis = slip.normalized();
            let pull = slip * (LATCH_HOLD / (me.body.inverse_mass_at(jaw, axis) + v.body.inverse_mass_at(wound, axis)));
            for (i, at, impulse) in [(idx, jaw, pull), (prey, wound, pull * -1.0)] {
                let p = &mut self.players[i];
                p.body.apply_impulse(at, impulse);
                p.follow_body();
            }
            self.players[idx].body.latch = Some(latch);
        }
    }

    pub(crate) fn step_motion(&mut self, dt: f32) -> Vec<Strike> {
        self.hold_latches(dt);
        let numbing: Vec<i32> = self.players.iter().filter(|p| p.mutated(Mutation::Neurotoxin)).map(|p| p.peer_id).collect();
        let mut viscosity = vec![1.0_f32; self.players.len()];
        for (thickness, p) in viscosity.iter_mut().zip(&self.players) {
            if p.cocoon_active {
                *thickness += 7.0;
            }
            for b in self.bombs.iter().filter(|b| b.owner_peer != p.peer_id && (b.y - p.y).abs() <= LAYER_REACH) {
                let sticky = numbing.contains(&b.owner_peer);
                *thickness += if sticky { 1.9 } else { 0.8 } * b.concentration(p.pos, p.radius());
            }
            if self.obstacles.iter().any(|o| !o.solid() && (o.y - p.y).abs() < LAYER_REACH && (o.pos - p.pos).len() < o.radius) {
                *thickness += MAT_VISCOSITY;
            }
            if !p.input.free_move && p.input.move_z > 0.0 && p.vel.dot(Vec2::from_angle(p.heading)) > FLARE_SPEED {
                *thickness += FLARE_DRAG;
            }
        }

        for p in self.players.iter_mut().filter(|p| p.alive) {
            p.body.align(p.pos, p.vel, p.heading, p.ang_vel);
        }

        let mut actors: Vec<Actor> = self
            .players
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(index, p)| {
                let awake = if p.cocoon_active { 0.0 } else { 1.0 };
                let (steer, throttle, wish) = if p.input.free_move {
                    (p.free_steer() * awake, 0.0, p.free_wish() * awake)
                } else {
                    let steer = p.input.move_x.clamp(-1.0, 1.0) * awake * if p.lunge != 0.0 { LUNGE_STEER } else { 1.0 };
                    (steer, if p.lunge > 0.0 { 1.0 } else { (-p.input.move_z).clamp(-1.0, 1.0) } * awake, Vec2::ZERO)
                };
                let drive = Drive {
                    steer,
                    throttle,
                    jets: if p.jetting() && !p.cocoon_active { p.thrusters } else { 0 },
                    viscosity: viscosity[index] * if p.bursting() { BURST_VISCOSITY } else { 1.0 },
                    vigor: p.vigor(),
                    paralysed: p.stun > 0.0,
                    wish,
                    charge: p.charge,
                };
                Actor { index, y: p.y, drive, body: &mut p.body }
            })
            .collect();
        if self.tick % 2 == 1 {
            actors.reverse();
        }
        let strikes = body::step_actors(&mut actors, &mut self.fluid, self.arena_radius, dt);

        for p in self.players.iter_mut().filter(|p| p.alive) {
            p.pos = p.body.com;
            p.vel = p.body.vel;
            p.heading = p.body.angle;
            p.ang_vel = p.body.spin;
            p.rise += ((p.depth.y_height() - p.y) * RISE_STIFFNESS - p.rise * RISE_DAMPING) * dt;
            p.y += p.rise * dt;
        }
        strikes
    }

    pub(crate) fn land_strikes(&mut self, strikes: Vec<Strike>) {
        for strike in strikes {
            self.land(strike);
        }
    }

    fn land(&mut self, s: Strike) {
        if self.are_friends(s.attacker, s.victim) {
            return;
        }
        let y = (self.players[s.attacker].y + self.players[s.victim].y) * 0.5;
        if let StrikeKind::Parry { victim_slot } = s.kind {
            if s.thrust < PIERCE_SPEED {
                return;
            }
            let [a, v] = [s.attacker, s.victim].map(|idx| &self.players[idx]);
            if a.input.free_move && v.input.free_move {
                let lead = a.commitment() - v.commitment();
                if !a.bursting() && !v.bursting() {
                    return;
                }
                if lead > BREAKTHROUGH_LEAD {
                    return self.break_through(&s);
                }
                if -lead > BREAKTHROUGH_LEAD {
                    return self.break_through(&Strike { attacker: s.victim, victim: s.attacker, slot: victim_slot, ..s });
                }
            }
            let (a, v) = (a.pos, v.pos);
            self.players[s.attacker].crash_into(v);
            self.players[s.victim].crash_into(a);
            self.knock_apart(&s, CLASH_PARTING + CLASH_PER_SPEED * s.closing_speed, 1.0);
            let level = |p: &PlayerCell, slot: usize| p.organs.get(slot).map_or(1.0, OrganSlot::power);
            let (attacker_level, victim_level) = (level(&self.players[s.attacker], s.slot), level(&self.players[s.victim], victim_slot));
            for (idx, slot) in [(s.attacker, s.slot), (s.victim, victim_slot)] {
                if let Some(blade) = self.players[idx].organs.get_mut(slot) {
                    blade.wear(0.02);
                }
            }
            self.events.push(SimEvent::at(EVENT_BLOCK_CLANG, s.at, y, s.closing_speed / 8.0, 1.0));
            let broken = self.players[s.attacker].damage_organ_at(s.slot, 3.0 + victim_level * 2.0 + s.impact_energy * 0.03);
            self.shed(s.attacker, broken);
            let broken = self.players[s.victim].damage_organ_at(victim_slot, 3.0 + attacker_level * 2.0 + s.impact_energy * 0.03);
            self.shed(s.victim, broken);
            return;
        }

        let Some(&weapon) = self.players[s.attacker].organs.get(s.slot) else { return };
        let held = self.players[s.attacker].on_limb(s.slot);
        let heft = self.heft(&s, weapon.kind == OrganKind::Mandible, held);
        if heft <= 0.05 {
            return;
        }
        let side = 1.0 + BACK_BONUS * (0.5 - s.mount.cos());
        let (origin, grip) = if held {
            (Origin::Hand(weapon.kind), HELD_GRIP * (1.0 + WHIP * self.players[s.attacker].limb_of(s.slot).map_or(0.0, |l| l.wind)))
        } else {
            (Origin::Blade(weapon.kind), BODY_GRIP)
        };
        let interrupts = self.players[s.victim].charge > INTERRUPTIBLE_CHARGE;
        let counter = if interrupts { INTERRUPT_BONUS } else { 1.0 };
        let verdict = self.stab(&s, weapon, origin, heft, side * grip * counter);
        if matches!(verdict, Verdict::Ignored) {
            return;
        }
        if let (true, Verdict::Landed(dealt)) = (interrupts, verdict) {
            let victim = &mut self.players[s.victim];
            victim.drop_charge();
            victim.stun = victim.stun.max(INTERRUPT_STUN);
            self.events.push(SimEvent::at(EVENT_CHITIN_CRACK, s.at, y, dealt, victim.peer_id as f32));
        }
        if weapon.kind != OrganKind::Mandible {
            self.knock_apart(&s, KNOCK + KNOCK_PER_HEFT * heft, if held { HELD_RECOIL } else { 1.0 });
        }
        if matches!(verdict, Verdict::Blocked(_)) && !held && heft > REBUFF_HEFT {
            self.rebuff(&s, heft);
        }
    }

    fn break_through(&mut self, s: &Strike) {
        let Some(&weapon) = self.players[s.attacker].organs.get(s.slot) else { return };
        let heavy = &self.players[s.attacker];
        let (heft, carry) = (heavy.strike_heft(), heavy.burst_velocity() * BREAKTHROUGH_CARRY);
        let verdict = self.stab(s, weapon, Origin::Blade(weapon.kind), heft, BODY_GRIP * BREAKTHROUGH_CHIP);
        if matches!(verdict, Verdict::Ignored) {
            return;
        }
        let along = (self.players[s.victim].pos - self.players[s.attacker].pos).normalized();
        let heavy = &mut self.players[s.attacker];
        heavy.ramming = 0.0;
        heavy.shove((carry - heavy.vel) * heavy.body.mass);
        let light = &mut self.players[s.victim];
        light.end_burst();
        light.shove((carry + along * (KNOCK + KNOCK_PER_HEFT * heft) - light.vel) * light.body.mass);
        light.stun = light.stun.max(BREAKTHROUGH_STUN);
    }

    fn stab(&mut self, s: &Strike, weapon: OrganSlot, origin: Origin, heft: f32, share: f32) -> Verdict {
        let y = (self.players[s.attacker].y + self.players[s.victim].y) * 0.5;
        let bite = weapon.kind == OrganKind::Mandible;
        let force = (9.0 + weapon.power() * 5.8) * heft * share * self.melee_heat(s.victim, s.attacker, weapon.kind);
        let (harm, force) = if bite { (Harm::Bite, force * JAW_FORCE) } else { (Harm::Pierce, force) };
        let verdict = self.deliver(Blow { attacker: s.attacker, victim: s.victim, origin, harm, force, at: s.at });
        let (dealt, blocked) = match verdict {
            Verdict::Ignored => return verdict,
            Verdict::Blocked(dealt) => (dealt, true),
            Verdict::Landed(dealt) => (dealt, false),
        };
        let foe = self.players[s.victim].pos;
        let attacker = &mut self.players[s.attacker];
        if attacker.striking() && !blocked {
            attacker.connect();
        } else {
            attacker.crash_into(foe);
        }
        let victim = &mut self.players[s.victim];
        let kind = if blocked { EVENT_BLOCK_CLANG } else { EVENT_PIERCE };
        let normal = victim.body.mount_dir(s.mount);
        let out = normal.angle();
        if blocked {
            victim.wear(OrganKind::Armor, 0.02);
        } else if dealt >= SOLID_HIT {
            let torn = victim.body.mount_velocity(s.mount) + normal * 5.0;
            self.spawn_flesh(s.at + normal * 0.5, y, torn, dealt * FLESH_PER_DAMAGE);
        }
        self.events.push(SimEvent::at(kind, s.at, y, if blocked { s.closing_speed / 8.0 } else { dealt }, out));
        self.aftermath(s, weapon.kind, force, dealt, blocked);
        verdict
    }

    fn heft(&self, s: &Strike, bite: bool, held: bool) -> f32 {
        let (attacker, victim) = (&self.players[s.attacker], &self.players[s.victim]);
        if !bite {
            if attacker.input.free_move && !held {
                return if s.thrust > PIERCE_SPEED { attacker.strike_heft() } else { 0.0 };
            }
            let heavy = if held { HELD_HEAVY_SPEED } else { HEAVY_SPEED };
            let cut = |heavy: f32| CLEAN_CUT + (1.0 - CLEAN_CUT) * ((s.thrust - PIERCE_SPEED) / (heavy - PIERCE_SPEED));
            let heft = if attacker.input.free_move { cut(heavy).min(1.0).max(cut(TORPEDO_SPEED)) } else { cut(heavy) };
            return if s.thrust > PIERCE_SPEED { heft.min(MAX_HEFT) } else { 0.0 };
        }
        let slack = BITE_SPEED * 0.3;
        let exposed = victim.exposed_to(attacker);
        if s.thrust < slack * (1.0 - exposed) {
            return 0.0;
        }
        let nibble = match (held, s.mount.cos() < NAPE) {
            (true, _) => HELD_NIBBLE_HEFT,
            (false, true) => NAPE_HEFT,
            (false, false) => NIBBLE_HEFT,
        };
        nibble + (MAX_HEFT - nibble) * exposed
    }

    pub(crate) fn finish(&mut self, _victim: usize) {}

    pub(crate) fn break_clinches(&mut self, dt: f32) {
        let mut pressed = vec![false; self.players.len()];
        for i in 0..self.players.len() {
            for j in i + 1..self.players.len() {
                let (a, b) = (&self.players[i], &self.players[j]);
                let held = a.holds(b.peer_id) || b.holds(a.peer_id) || a.grabs(b.peer_id) || b.grabs(a.peer_id);
                let drift = (a.vel * a.body.mass + b.vel * b.body.mass) * (1.0 / (a.body.mass + b.body.mass));
                let free = a.input.free_move && b.input.free_move;
                let chase = !free && drift.len() > CHASE_SPEED;
                if !a.alive || !b.alive || held || chase || (a.y - b.y).abs() > LAYER_REACH || !a.body.rubs(&b.body) {
                    continue;
                }
                (pressed[i], pressed[j]) = (true, true);
                let (patience, wary) = if free { (FREE_CLINCH_SECONDS, FREE_WARY) } else { (CLINCH_SECONDS, WARY) };
                if a.pressed.min(b.pressed) < patience {
                    continue;
                }
                let away = (b.pos - a.pos).normalized();
                let (at, y) = ((a.pos + b.pos) * 0.5, (a.y + b.y) * 0.5);
                let kick = away * (RECOIL * a.body.mass * b.body.mass / (a.body.mass + b.body.mass));
                self.players[i].shove(kick * -1.0);
                self.players[j].shove(kick);
                (self.players[i].pressed, self.players[j].pressed) = (wary, wary);
                self.wave(WaveKind::Blast, at, y, 2.0);
            }
        }
        for (p, pressed) in self.players.iter_mut().zip(pressed) {
            p.pressed = if pressed { p.pressed + dt } else { (p.pressed - dt * CLINCH_FORGETS).max(0.0) };
        }
    }

    fn knock_apart(&mut self, s: &Strike, speed: f32, recoil: f32) {
        let (a, v) = (&self.players[s.attacker], &self.players[s.victim]);
        let along = (v.pos - a.pos).normalized();
        let shared = a.body.mass * v.body.mass / (a.body.mass + v.body.mass);
        let parting = speed - (v.vel - a.vel).dot(along);
        let kick = along * (shared * parting.max(0.0));
        let v = &mut self.players[s.victim];
        v.body.apply_impulse(s.at, kick);
        v.follow_body();
        self.players[s.attacker].shove(kick * -recoil);
    }

    fn rebuff(&mut self, s: &Strike, heft: f32) {
        let along = (self.players[s.victim].pos - self.players[s.attacker].pos).normalized();
        let a = &mut self.players[s.attacker];
        a.shove(along * (-REBUFF * heft));
        a.stun = a.stun.max(REBUFF_STUN);
    }

    fn aftermath(&mut self, s: &Strike, weapon: OrganKind, force: f32, dealt: f32, blocked: bool) {
        let a = &mut self.players[s.attacker];
        a.riposte = 0.0;
        a.ambush = 0.0;
        if !(weapon == OrganKind::Spike && a.mutated(Mutation::Serrated)) {
            if let Some(blade) = a.organs.get_mut(s.slot) {
                blade.wear(if blocked { 0.05 } else { 0.03 });
            }
        }
        let (peer, fangs, venom) = (a.peer_id, a.wired(Synergy::VenomFangs), 1.4 + 0.7 * a.organ_power(OrganKind::Toxin).sqrt());
        if weapon == OrganKind::Mandible && !blocked {
            let (a, v) = (&self.players[s.attacker], &self.players[s.victim]);
            let pull = (a.vel - v.vel) * (JAW_GRIP * a.body.mass * v.body.mass / (a.body.mass + v.body.mass));
            self.players[s.victim].shove(pull);
            let peer = self.players[s.victim].peer_id;
            let a = &mut self.players[s.attacker];
            a.shove(pull * -1.0);
            if !a.on_limb(s.slot) {
                a.body.latch = Some(Latch { peer, jaw: a.organs[s.slot].angle_offset, wound: s.mount, left: LATCH_SECONDS });
            }
        }
        let v = &mut self.players[s.victim];
        if weapon == OrganKind::Spike && !blocked {
            v.bleeding += dealt * BLEED_SHARE;
        }
        if fangs && !blocked {
            (v.venom, v.venom_peer, v.venom_bite) = (FANG_SECONDS, peer, venom);
        }
        if blocked && v.wired(Synergy::ThornShell) {
            self.deliver(Blow { attacker: s.victim, victim: s.attacker, origin: Origin::Counter, harm: Harm::Pierce, force: force * THORNS, at: s.at });
        }
        if blocked && self.players[s.victim].wired(Synergy::LiveShell) {
            self.zap(s.victim, s.attacker, s.at);
        }
    }

    pub(crate) fn step_rams(&mut self) {
        for idx in self.turns() {
            let p = &self.players[idx];
            if !p.alive || !p.wired(Synergy::Battering) || p.ramming == 0.0 || p.energy < RAM_ENERGY {
                continue;
            }
            for i in 0..self.players.len() {
                let (p, v) = (&self.players[idx], &self.players[i]);
                if i == idx || !v.alive || (p.y - v.y).abs() > LAYER_REACH {
                    continue;
                }
                let surface = p.body.nearest_surface(v.pos);
                let gap = v.body.nearest_surface(surface.point).distance;
                let along = (v.pos - p.pos).normalized();
                let (drive, closing) = (p.vel.dot(along), (p.vel - v.vel).dot(along));
                if !p.body.armored[surface.edge] || gap > 0.45 * p.body.scale || drive.min(closing) < RAM_SPEED {
                    continue;
                }
                let (at, y, mass) = (surface.point, p.y, p.body.mass);
                let force = closing * RAM_DAMAGE * (0.6 + 0.4 * p.organ_power(OrganKind::Armor)).min(1.8);
                let (dealt, stun) = match self.deliver(Blow { attacker: idx, victim: i, origin: Origin::Ram, harm: Harm::Crush, force, at }) {
                    Verdict::Ignored => continue,
                    Verdict::Blocked(dealt) => (dealt, 0.15),
                    Verdict::Landed(dealt) => (dealt, 0.35),
                };
                let v = &mut self.players[i];
                v.stun = v.stun.max(stun);
                v.shove(along * (mass * closing * 0.5));
                let foe = v.pos;
                let p = &mut self.players[idx];
                p.energy -= RAM_ENERGY;
                p.ramming = 0.0;
                p.crash_into(foe);
                p.shove(along * (-RAM_STOP * mass * drive));
                self.events.push(SimEvent::at(EVENT_CRUSH, at, y, dealt, along.angle()));
                break;
            }
        }
    }

    pub(crate) fn shed(&mut self, idx: usize, broken: Option<(OrganKind, f32)>) {
        let Some((kind, world_angle)) = broken else { return };
        let p = &self.players[idx];
        let mount = wrap_angle(world_angle - p.heading);
        let out = p.body.mount_dir(mount);
        let at = p.body.mount_point(mount) + out * 0.6;
        let vel = p.body.mount_velocity(mount) + out * 4.5;
        let y = p.y;
        self.events.push(SimEvent::at(EVENT_ORGAN_BREAK, at, y, kind as u8 as f32, world_angle));
        self.spawn_pickup(PickupKind::TornOrgan, kind, at, y, vel, TORN_ORGAN_VALUE);
    }

    pub(crate) fn step_vitals(&mut self, dt: f32) {
        for idx in self.turns() {
            let p = &mut self.players[idx];
            if !p.alive {
                continue;
            }
            if self.phase == MatchPhase::DryingPuddle && p.pos.len() > self.arena_radius - p.radius() * 1.2 {
                p.body.wound(wrap_angle(p.pos.angle() - p.heading), RIM_CARVE * dt);
                p.sap(RIM_DRAIN * dt);
                if p.body.max_wound() >= DISSOLVED {
                    p.hp = 0.0;
                }
            }
            if p.hp > 0.0 {
                continue;
            }
            let peer = p.peer_id;
            let was_king = peer == self.king_peer();
            let p = &mut self.players[idx];
            p.hp = 0.0;
            p.alive = false;
            p.lunge = 0.0;
            p.respawn_timer = if self.mode == GameMode::Duel { REMATCH_SECONDS } else { RESPAWN_SECONDS };
            let (pos, y, vel) = (p.pos, p.y, p.vel);
            p.ledger.deaths += 1;
            p.limbs.clear();
            p.held_graft = None;
            let slayer = if p.aggro_timer > 0.0 { p.last_attacker_peer } else { 0 };
            let pick = self.rng.usize(p.organs.len());
            let trophy = p.organs.get(pick).map(|organ| organ.kind);
            let boss = p.boss;
            for q in self.players.iter_mut().filter(|q| q.peer_id == slayer && q.alive) {
                q.kills += 1;
                q.energy = q.max_energy;
                (q.dash_cooldown, q.bleeding, q.venom) = (0.0, 0.0, 0.0);
            }
            self.events.push(SimEvent::at(EVENT_CELL_DEATH, pos, y, peer as f32, 1.0));
            self.fluid.inject_vortex(pos, 5.0, 0.0, -7.0);
            self.wave(WaveKind::Blast, pos, y, 4.5);
            let scraps = [(PickupKind::Flesh, OrganKind::Flagellum, SCRAP_VALUE); DEATH_SCRAPS];
            let royal = [(PickupKind::Flesh, OrganKind::Flagellum, ROYAL_SCRAP_VALUE); ROYAL_SCRAPS];
            let bounty = if was_king { &royal[..] } else { &[] };
            let remains: Vec<_> = trophy.map(|organ| (PickupKind::TornOrgan, organ, TROPHY_VALUE)).into_iter().chain(scraps).chain(bounty.iter().copied()).collect();
            let arc = core::f32::consts::TAU / remains.len() as f32;
            for (k, (kind, organ, value)) in remains.into_iter().enumerate() {
                let out = Vec2::from_angle(k as f32 * arc + self.rng.next_f32());
                let fling = self.rng.range(2.0, 6.0);
                self.spawn_pickup(kind, organ, pos + out * 0.8, y, vel + out * fling, value);
            }
            let heir = self.players.iter().position(|q| was_king && q.peer_id == slayer && q.alive && q.genome.offer.is_none());
            if let Some(heir) = heir {
                self.offer(heir);
            }
            if let Some(kind) = boss {
                self.boss_falls(idx, kind);
            }
        }
    }

    pub(crate) fn step_bombs(&mut self, dt: f32) {
        let mut doses: Vec<(usize, i32, f32, Vec2)> = Vec::new();
        let mut remains = Vec::new();
        for b in &mut self.bombs {
            b.ttl -= dt;
            b.active = b.ttl > 0.0;
            b.radius = (b.radius * b.radius + 4.0 * PUFF_DIFFUSION * dt * (1.0 - b.radius / b.max_radius).max(0.0)).sqrt();
            let follow = 1.0 - (-4.2 * dt).exp();
            b.vel += (self.fluid.sample(b.pos) - b.vel) * follow;
            b.pos += b.vel * dt;

            let spares_owner = b.ttl >= b.max_ttl - PUFF_ARMING;
            for (idx, p) in self.players.iter().enumerate() {
                if !p.alive || spares_owner && p.peer_id == b.owner_peer || (p.y - b.y).abs() > LAYER_REACH {
                    continue;
                }
                let dose = b.damage * b.concentration(p.pos, p.radius());
                match doses.iter_mut().find(|d| (d.0, d.1) == (idx, b.owner_peer)) {
                    Some(d) => (d.2, d.3) = (d.2 + dose, d.3 + (b.pos - p.pos) * dose),
                    None if dose > 0.0 => doses.push((idx, b.owner_peer, dose, (b.pos - p.pos) * dose)),
                    None => {}
                }
            }
            for m in &mut self.primitives {
                if !m.active || m.species == PrimitiveSpecies::Photocyte || (m.y - b.y).abs() > 4.2 {
                    continue;
                }
                let dose = b.concentration(m.pos, m.radius);
                m.hp -= b.damage * dose * dt;
                if dose > 0.0 && m.hp <= 0.0 {
                    m.active = false;
                    remains.push(m.clone());
                }
            }
        }
        self.bombs.retain(|b| b.active);
        for (idx, owner, strength, lean) in doses {
            if self.players[idx].grace > 0.0 {
                continue;
            }
            let dose = (CLOUD_DOSE * (1.0 - (-strength / CLOUD_DOSE).exp())).max(CLOUD_LEAST_DOSE) * dt;
            match self.players.iter().position(|p| p.peer_id == owner) {
                Some(o) if self.are_friends(o, idx) => continue,
                Some(o) if o == idx => {
                    let p = &mut self.players[idx];
                    p.endure(dose, Harm::Venom, p.pos + lean * (1.0 / strength));
                }
                Some(o) => {
                    self.harm(idx, o, dose, Harm::Venom);
                }
                None => self.players[idx].sap(dose),
            }
            let p = &mut self.players[idx];
            p.hit_flash = p.hit_flash.max(0.30);
            let mount = wrap_angle(lean.angle() - p.heading);
            if let Some(plate) = p.find_covering_organ(mount, true, false) {
                let broken = p.damage_organ_at(plate, dose * Harm::Venom.plate_shred());
                self.shed(idx, broken);
            } else {
                let soak = &mut p.exposure[Harm::Venom as usize];
                *soak = soak.max(ACID_SOAK_SECONDS);
                let necrosis = if p.body.wound_at(mount) >= OPEN_WOUND { NECROSIS } else { 1.0 };
                p.body.wound(mount, dose * ACID_CARVE * necrosis);
                if p.body.wound_at(mount) >= DISSOLVED {
                    p.hp -= p.max_hp;
                }
                self.detach_unsupported_organs(idx);
            }
        }
        for prey in remains {
            self.rupture(&prey, prey.vel);
        }
    }

    pub fn settle(&mut self, peer: i32, dt: f32) {
        let paused: Vec<(Vec2, f32)> = self.players.iter().map(|p| (p.vel, p.ang_vel)).collect();
        for p in self.players.iter_mut().filter(|p| p.alive && p.peer_id != peer) {
            p.body.align(p.pos, Vec2::ZERO, p.heading, 0.0);
        }
        let mut actors: Vec<Actor> = self
            .players
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.alive)
            .map(|(index, p)| Actor {
                index,
                y: p.y,
                drive: Drive { viscosity: 1.0, ..Drive::default() },
                body: &mut p.body,
            })
            .collect();
        body::step_actors(&mut actors, &mut self.fluid, self.arena_radius, dt);
        for (p, (vel, spin)) in self.players.iter_mut().zip(paused).filter(|(p, _)| p.alive) {
            p.pos = p.body.com;
            p.heading = p.body.angle;
            (p.vel, p.ang_vel) = if p.peer_id == peer { (p.body.vel, p.body.spin) } else { (vel, spin) };
        }
        for i in 0..self.players.len() {
            if self.players[i].alive {
                self.clear_morsels_from(i);
            }
        }
    }

    pub fn predict(&mut self, dt: f32) {
        self.time += dt;
        self.fluid.step(dt, self.time);
        self.step_motion(dt);
        for m in self.primitives.iter_mut().filter(|m| m.active) {
            m.pos += m.vel * dt;
            m.phase += dt * m.vel.len();
        }
        for b in &mut self.bombs {
            b.pos += b.vel * dt;
        }
        for k in &mut self.pickups {
            k.pos += k.vel * dt;
        }
        for d in &mut self.darts {
            d.pos += d.vel * dt;
        }
        for o in &mut self.obstacles {
            o.pos += o.vel * dt;
        }
        for l in self.players.iter_mut().flat_map(|p| &mut p.limbs) {
            l.tip += l.vel * dt;
        }
        self.players.iter_mut().for_each(PlayerCell::restrain_limbs);
        self.step_waves(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn pool(gap: f32) -> WorldSim {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.fluid.calm_water = true;
        sim.banish_wilds();
        sim.add_player(1, false, 1);
        let p = &mut sim.players[0];
        (p.pos, p.depth, p.y, p.grace) = (Vec2::new(gap, 0.0), DepthLayer::Pelagic, DepthLayer::Pelagic.y_height(), 0.0);
        p.regrow_body();
        sim
    }

    fn tear(sim: &mut WorldSim, kind: OrganKind) {
        sim.spawn_pickup(PickupKind::TornOrgan, kind, Vec2::ZERO, DepthLayer::Pelagic.y_height(), Vec2::ZERO, TORN_ORGAN_VALUE);
    }

    fn wait(sim: &mut WorldSim, seconds: f32) {
        (0..(seconds / DT).round() as usize).for_each(|_| sim.step(DT));
    }

    fn organs(sim: &WorldSim) -> usize {
        sim.pickups.iter().filter(|k| k.kind == PickupKind::TornOrgan).count()
    }

    #[test]
    fn a_severed_organ_drifts_without_ever_going_off() {
        for kind in [OrganKind::Toxin, OrganKind::Shock, OrganKind::Vacuole, OrganKind::Spike] {
            let mut sim = pool(3.0);
            tear(&mut sim, kind);
            sim.events.clear();
            (0..120).for_each(|_| sim.step_bombs(DT));
            let p = &sim.players[0];
            assert_eq!((organs(&sim), sim.bombs.len(), sim.waves.len(), sim.events.len()), (1, 0, 0, 0), "{kind:?} went off");
            assert_eq!((p.hp, p.stun, p.vel), (p.max_hp, 0.0, Vec2::ZERO), "{kind:?} touched a cell");
        }
    }

    fn act(sim: &mut WorldSim, wasd: Vec2, aim: Vec2, jet: bool, shock: bool) {
        sim.set_player_input(1, PlayerInput { move_x: wasd.x, move_z: wasd.y, aim_x: aim.x, aim_z: aim.y, jet, shock, free_move: true, ..Default::default() });
        sim.step(DT);
    }

    fn strike(sim: &mut WorldSim, held: usize) -> f32 {
        let aim = sim.players[0].pos + Vec2::new(9.0, 0.0);
        (0..held).for_each(|_| act(sim, Vec2::ZERO, aim, false, true));
        while sim.players[0].lunge == 0.0 {
            act(sim, Vec2::ZERO, aim, false, false);
        }
        sim.players[0].vel.x
    }

    #[test]
    fn free_move_dash_bursts_along_wasd_or_cursor() {
        let (idle, cursor) = (Vec2::ZERO, Vec2::new(0.0, -9.0));
        for (wasd, aim, course) in [
            (Vec2::new(0.0, 1.0), cursor, Vec2::new(0.0, 1.0)),
            (Vec2::new(-0.6, 0.6), cursor, Vec2::new(-1.0, 1.0).normalized()),
            (idle, cursor, Vec2::new(0.0, -1.0)),
            (idle, idle, Vec2::new(1.0, 0.0)),
        ] {
            let mut sim = pool(0.0);
            let p = &mut sim.players[0];
            p.shove(course.perp() * (4.0 * p.body.mass));
            let (energy, burst) = (p.energy, HYDRO_SPEED * p.vigor());
            act(&mut sim, wasd, aim, true, false);
            let p = &sim.players[0];
            assert!(p.vel.normalized().dot(course) > 0.98, "{wasd:?} dashed along {:?}", p.vel);
            assert!((burst * 0.8..burst * 1.01).contains(&p.vel.len()), "{} of {burst}", p.vel.len());
            assert_eq!(p.energy, energy - HYDRO_ENERGY);
            act(&mut sim, wasd, aim, false, false);
            let spent = sim.players[0].energy;
            act(&mut sim, wasd, aim, true, false);
            assert!(sim.players[0].energy > spent, "a dash must reload before the next one");
        }
    }

    #[test]
    fn free_move_charge_lunge_scales_with_hold_and_wounds_target() {
        let [jab, half, full] = [1, 14, 40].map(|held| strike(&mut pool(0.0), held));
        assert!((17.0..20.0).contains(&jab) && half > jab + 2.4 && full > half + 4.0, "jab {jab}, half {half}, full {full}");

        let wound = |held: usize| {
            let mut sim = rivals(5.0);
            let hp = sim.players[1].hp;
            strike(&mut sim, held);
            (0..30).for_each(|_| act(&mut sim, Vec2::ZERO, Vec2::new(9.0, 0.0), false, false));
            hp - sim.players[1].hp
        };
        let [jab, half, full] = [1, 14, 40].map(wound);
        assert!(jab > 5.0 && half > jab + 4.0 && full > half + 4.0, "jab cost {jab}, half {half}, full {full}");
    }

    #[test]
    fn free_move_dash_cancels_charge_for_feint() {
        let mut sim = pool(0.0);
        let (aside, aim) = (Vec2::new(0.0, 1.0), Vec2::new(9.0, 0.0));
        (0..20).for_each(|_| act(&mut sim, Vec2::ZERO, aim, false, true));
        assert!(sim.players[0].charge > 0.5);
        act(&mut sim, aside, aim, true, true);
        let p = &sim.players[0];
        assert!(p.charge == 0.0 && p.lunge == 0.0 && p.vel.y > 10.0, "charge {}, lunge {}, {:?}", p.charge, p.lunge, p.vel);
        (0..30).for_each(|_| act(&mut sim, Vec2::ZERO, aim, false, true));
        assert_eq!(sim.players[0].charge, 0.0, "a feint must not wind up again under the same press");
        act(&mut sim, Vec2::ZERO, aim, false, false);
        assert_eq!(sim.players[0].lunge, 0.0, "letting go after a feint must not strike");
        act(&mut sim, Vec2::ZERO, aim, false, true);
        assert!(sim.players[0].charge > 0.0);
    }

    const EAST: Vec2 = Vec2 { x: 1.0, y: 0.0 };
    const FAR: Vec2 = Vec2 { x: 60.0, y: 0.0 };

    fn travel(sim: &mut WorldSim, seconds: f32, wasd: Vec2, jet: bool) -> Vec2 {
        let from = sim.players[0].pos;
        (0..(seconds / DT).round() as usize).for_each(|_| act(sim, wasd, FAR, jet, false));
        sim.players[0].pos - from
    }

    fn cruising(wasd: Vec2) -> WorldSim {
        let mut sim = pool(0.0);
        travel(&mut sim, 1.0, wasd, false);
        sim
    }

    #[test]
    fn a_dash_covers_three_times_the_ground_of_a_swim_in_every_direction() {
        let north = EAST.perp();
        let walk = travel(&mut cruising(EAST), 0.25, EAST, false).x;
        assert!((1.9..2.4).contains(&walk), "walked {walk}");
        for (name, before, course) in [
            ("rest, forward", Vec2::ZERO, EAST),
            ("rest, sideways", Vec2::ZERO, north),
            ("strafe, forward", north, EAST),
            ("swim, sideways", EAST, north),
            ("swim, back", EAST, -EAST),
        ] {
            let gone = travel(&mut cruising(before), 0.25, course, true);
            let (ahead, aside) = (gone.dot(course), gone.dot(course.perp()).abs());
            assert!((6.6..7.4).contains(&ahead) && ahead > walk * 3.0 && aside < 0.2, "{name}: {ahead} ahead, {aside} aside");
        }
    }

    #[test]
    fn a_lunge_flies_as_far_as_it_was_charged() {
        let lunge = |held: usize, seconds: f32| {
            let mut sim = pool(0.0);
            (0..held).for_each(|_| act(&mut sim, Vec2::ZERO, FAR, false, true));
            travel(&mut sim, seconds, Vec2::ZERO, false).x
        };
        let jab = lunge(4, 0.25);
        assert!((3.2..4.0).contains(&jab), "jabbed {jab}");
        let reach = [1, 2, 3, 4, 5, 6, 14, 30].map(|held| lunge(held, 0.30));
        assert!(reach.is_sorted(), "{reach:?}");
        assert!(reach[..4].iter().all(|jab| (3.2..4.2).contains(jab)), "{reach:?}");
        assert!((6.8..8.2).contains(&reach[7]), "{reach:?}");
    }

    #[test]
    fn mashing_the_lunge_gives_two_clean_strikes_a_second_and_no_twitching() {
        let mut sim = pool(0.0);
        let mut launches = Vec::new();
        let (mut slowest, mut widest, mut sharpest) = (f32::MAX, 0.0_f32, 0.0_f32);
        for tick in 0..60 {
            sim.events.clear();
            act(&mut sim, Vec2::ZERO, FAR, false, tick % 6 < 3);
            if sim.events.iter().any(|e| e.kind == EVENT_DASH) {
                launches.push(tick);
            }
            let p = &sim.players[0];
            slowest = slowest.min(p.vel.x);
            widest = widest.max(p.vel.y.abs());
            sharpest = sharpest.max(p.heading.abs());
        }
        assert_eq!(launches.len(), 2, "{launches:?}");
        assert!((launches[1] - launches[0]) as f32 * DT >= STRIKE_SECONDS + STRIKE_RECOVERY, "{launches:?}");
        assert!(slowest > -0.1 && widest < 0.3 && sharpest < 0.05, "back {slowest}, aside {widest}, turned {sharpest}");
    }

    fn rivals(gap: f32) -> WorldSim {
        let mut sim = pool(-gap);
        sim.add_player(2, false, 2);
        let q = &mut sim.players[1];
        (q.pos, q.heading, q.depth, q.y, q.grace) = (Vec2::ZERO, core::f32::consts::FRAC_PI_2, DepthLayer::Pelagic, DepthLayer::Pelagic.y_height(), 0.0);
        q.regrow_body();
        sim
    }

    #[test]
    fn a_landed_lunge_stops_dead_instead_of_ploughing_through() {
        let mut sim = rivals(5.0);
        let hp = sim.players[1].hp;
        strike(&mut sim, 30);
        while sim.players[1].hp == hp {
            assert!(sim.players[0].lunge > 0.0, "the lunge never landed");
            act(&mut sim, Vec2::ZERO, FAR, false, false);
        }
        let p = &sim.players[0];
        assert_eq!((p.lunge, p.burst_speed), (0.0, 0.0));
        let apart = |sim: &WorldSim| sim.players[1].pos.x - sim.players[0].pos.x;
        let landed = apart(&sim);
        for _ in 0..18 {
            act(&mut sim, Vec2::ZERO, FAR, false, false);
            assert!(landed > 0.0 && apart(&sim) >= landed, "landed {landed} apart, ploughed on to {}", apart(&sim));
        }
    }

    #[test]
    fn a_dash_breaks_off_a_lunge_and_a_stun_breaks_off_both() {
        let north = EAST.perp();
        let mut sim = pool(0.0);
        strike(&mut sim, 30);
        act(&mut sim, north, FAR, true, false);
        let p = &sim.players[0];
        assert!(p.lunge == 0.0 && p.lunge_cooldown > 0.0 && p.vel.normalized().dot(north) > 0.98, "{:?}", p.vel);
        sim.players[0].stun = 0.05;
        travel(&mut sim, 0.1, Vec2::ZERO, false);
        let p = &sim.players[0];
        assert!(p.stun == 0.0 && p.dash_timer == 0.0 && p.burst_speed == 0.0, "a stunned dash came back to life");
    }

    fn duel(gap: f32) -> WorldSim {
        let mut sim = rivals(gap);
        sim.players[1].heading = core::f32::consts::PI;
        sim.players[1].regrow_body();
        sim
    }

    fn trade(sim: &mut WorldSim, holds: [bool; 2]) {
        let seats = [0, 1].map(|i| sim.players[i].pos);
        for (i, shock) in holds.into_iter().enumerate() {
            let aim = seats[1 - i];
            sim.set_player_input(i as i32 + 1, PlayerInput { aim_x: aim.x, aim_z: aim.y, shock, free_move: true, ..Default::default() });
        }
        sim.events.clear();
        sim.step(DT);
    }

    fn clash(held: [usize; 2]) -> WorldSim {
        let mut sim = duel(8.0);
        let longest = held[0].max(held[1]);
        for tick in 0..longest + 60 {
            trade(&mut sim, held.map(|held| (longest - held..longest).contains(&tick)));
            if sim.events.iter().any(|e| matches!(e.kind, EVENT_BLOCK_CLANG | EVENT_PIERCE)) {
                return sim;
            }
        }
        panic!("the blades never met");
    }

    fn pierced(sim: &WorldSim) -> Option<f32> {
        sim.events.iter().find(|e| e.kind == EVENT_PIERCE).map(|e| e.param_a)
    }

    fn cut(held: usize, heading: f32) -> f32 {
        let mut sim = rivals(5.0);
        sim.players[1].heading = heading;
        sim.players[1].regrow_body();
        strike(&mut sim, held);
        loop {
            if let Some(dealt) = pierced(&sim) {
                return dealt;
            }
            assert!(sim.players[0].lunge > 0.0, "{held} ticks at {heading} never landed");
            act(&mut sim, Vec2::ZERO, FAR, false, false);
        }
    }

    #[test]
    fn a_jab_already_hurts_and_a_full_charge_hurts_far_more() {
        let (jab, full) = (cut(1, core::f32::consts::FRAC_PI_2), cut(40, core::f32::consts::FRAC_PI_2));
        assert!((25.0..28.0).contains(&jab) && (34.0..37.0).contains(&full) && full >= jab * 1.35, "jab {jab}, full {full}");
        let [jab, full] = [1, 40].map(|held| cut(held, core::f32::consts::PI));
        assert!(full >= jab * 1.9, "nose to nose: jab {jab}, full {full}");
    }

    #[test]
    fn every_tap_coils_for_a_readable_moment_and_never_gets_lost() {
        for held in 1..=6 {
            let mut sim = pool(0.0);
            let launch = (0..30).find(|&tick| {
                act(&mut sim, Vec2::ZERO, FAR, false, tick < held);
                sim.players[0].lunge > 0.0
            });
            let (launch, charge) = (launch.unwrap() as f32 * DT, sim.players[0].strike_charge);
            assert!((0.07..0.11).contains(&launch) && charge <= LIGHT_CHARGE, "held {held}: fired after {launch} s at {charge}");
        }
    }

    #[test]
    fn mashing_through_the_coil_still_fires_a_jab() {
        for period in 2..=6 {
            let mut sim = pool(0.0);
            let launched = (0..10).any(|tick| {
                act(&mut sim, Vec2::ZERO, FAR, false, tick % period == 0);
                sim.players[0].lunge > 0.0
            });
            assert!(launched && sim.players[0].strike_charge <= LIGHT_CHARGE, "every {period} ticks: {}", sim.players[0].strike_charge);
        }
    }

    fn whiffed(held: usize) -> WorldSim {
        overshot(pool(0.0), held)
    }

    fn overshot(mut sim: WorldSim, held: usize) -> WorldSim {
        strike(&mut sim, held);
        while sim.players[0].lunge > 0.0 {
            act(&mut sim, Vec2::ZERO, FAR, false, false);
        }
        sim
    }

    #[test]
    fn a_whiff_glides_on_momentum_and_answers_a_dash_at_once() {
        let north = EAST.perp();
        for (held, least) in [(1, 1.7), (40, 2.6)] {
            let mut sim = whiffed(held);
            let p = &sim.players[0];
            assert!(p.overshooting() && p.strike_charge > 0.0 && (p.recovery, p.burst_speed) == (0.0, 0.0));
            let glide = travel(&mut sim, STRIKE_FOLLOW_THROUGH, Vec2::ZERO, false).x;
            assert_eq!((sim.players[0].ramming, sim.players[0].strike_charge), (0.0, 0.0));
            assert!((least..least + 0.6).contains(&glide), "held {held}: glided {glide}");

            let mut sim = whiffed(held);
            act(&mut sim, north, FAR, true, false);
            let p = &sim.players[0];
            assert!(p.dash_timer == HYDRO_SECONDS && !p.overshooting() && p.vel.normalized().dot(north) > 0.98, "{:?}", p.vel);
        }
    }

    #[test]
    fn a_hit_in_the_overshoot_glide_still_bites() {
        for (held, gap, least) in [(1, 7.0, 19.5), (40, 12.0, 30.0)] {
            let mut sim = overshot(rivals(gap), held);
            assert_eq!(sim.players[1].hp, sim.players[1].max_hp);
            let dealt = loop {
                let p = &sim.players[0];
                assert!(p.lunge == 0.0 && p.ramming > 0.0, "held {held}: the glide never landed");
                act(&mut sim, Vec2::ZERO, FAR, false, false);
                if let Some(dealt) = pierced(&sim) {
                    break dealt;
                }
            };
            let p = &sim.players[0];
            assert!((least..least + 3.0).contains(&dealt) && dealt < cut(held, core::f32::consts::FRAC_PI_2), "held {held} dealt {dealt}");
            assert_eq!((p.ramming, p.strike_charge), (0.0, 0.0), "held {held}");
        }
    }

    #[test]
    fn a_spent_or_stunned_strike_has_no_bite_left() {
        let mut sim = overshot(rivals(10.0), 1);
        let touched = (0..90).filter(|_| {
            act(&mut sim, EAST, FAR, false, false);
            sim.players[0].body.rubs(&sim.players[1].body)
        });
        assert!(touched.count() > 0);
        assert_eq!(sim.players[1].hp, sim.players[1].max_hp);

        let mut sim = pool(0.0);
        strike(&mut sim, 40);
        sim.players[0].stun = 0.05;
        act(&mut sim, Vec2::ZERO, FAR, false, false);
        let p = &sim.players[0];
        assert_eq!((p.lunge, p.ramming, p.strike_heft()), (0.0, 0.0, 0.0));
    }

    #[test]
    fn an_overshoot_turns_and_swims_heavily_only_while_it_glides() {
        let mut sim = whiffed(40);
        let p = &mut sim.players[0];
        (p.input.move_z, p.input.aim_z) = (1.0, 60.0);
        let gliding = (p.free_steer(), p.free_wish().y);
        p.ramming = 0.0;
        let free = (p.free_steer(), p.free_wish().y);
        assert!(free.0 > 0.0 && free.1 == 1.0);
        assert_eq!(gliding, (free.0 * OVERSHOOT_STEER, OVERSHOOT_WISH));
    }

    #[test]
    fn a_sideways_dash_sidesteps_a_lunge_that_flies_straight_past() {
        for (held, gap, least) in [(1, 6.0, 0.4), (14, 6.0, 1.5), (40, 8.0, 3.0)] {
            let mut sim = rivals(gap);
            strike(&mut sim, held);
            let mut yaw = 0.0_f32;
            for tick in 0..45 {
                let alarmed = tick >= 4;
                sim.set_player_input(2, PlayerInput { move_z: if alarmed { 1.0 } else { 0.0 }, jet: alarmed, free_move: true, ..Default::default() });
                let prey = sim.players[1].pos;
                act(&mut sim, Vec2::ZERO, prey, false, false);
                let p = &sim.players[0];
                if p.lunge > 0.0 {
                    assert!(p.pos.y.abs() < 0.1, "held {held}: curved {} aside", p.pos.y);
                    yaw = yaw.max(p.heading.abs());
                }
            }
            let [p, q] = [0, 1].map(|i| &sim.players[i]);
            assert!(q.hp == q.max_hp && p.recovery == 0.0 && p.pos.x > least, "held {held}: cost {}, ended at {}", q.max_hp - q.hp, p.pos.x);
            assert!(yaw < 0.1, "held {held}: turned {yaw} in flight");
        }
    }

    fn hunt(sim: &mut WorldSim, coiling: bool, slipping: bool, lead: f32) {
        sim.set_player_input(2, PlayerInput { move_z: if slipping { 1.0 } else { 0.0 }, jet: slipping, free_move: true, ..Default::default() });
        let prey = &sim.players[1];
        let aim = prey.pos + prey.vel * lead;
        act(sim, Vec2::ZERO, aim, false, coiling);
    }

    #[test]
    fn a_coil_commits_to_its_line_once_it_builds_past_a_tap() {
        let mut sim = pool(0.0);
        let behind = Vec2::from_angle(2.6) * 60.0;
        while sim.players[0].charge < CHARGE_LOCK_AT {
            act(&mut sim, Vec2::ZERO, behind, false, true);
        }
        let locked = sim.players[0].heading;
        while sim.players[0].charge < 1.0 {
            act(&mut sim, Vec2::ZERO, behind, false, true);
        }
        let drift = sim.players[0].heading - locked;
        assert!(locked > 0.5 && (0.0..0.22).contains(&drift), "locked at {locked}, drifted {drift}");
    }

    #[test]
    fn a_dash_early_in_the_coil_leaves_the_lunge_far_off_its_line() {
        for (gap, held, lead) in [4.0, 5.0, 6.0, 8.0].into_iter().flat_map(|gap| [14, 20, 30, 40].into_iter().flat_map(move |held| [0.0, 0.2].map(|lead| (gap, held, lead)))) {
            let mut sim = rivals(gap);
            (0..8).for_each(|_| hunt(&mut sim, true, false, lead));
            assert!((0.2..0.3).contains(&sim.players[0].charge), "{}", sim.players[0].charge);
            (8..held).for_each(|_| hunt(&mut sim, true, true, lead));
            hunt(&mut sim, false, true, lead);
            let [p, q] = [0, 1].map(|i| &sim.players[i]);
            let (yaw, miss) = (p.heading, p.burst_dir.perp().dot(q.pos - p.pos));
            assert!(p.lunge > 0.0 && yaw < 0.3 && miss > 3.0, "gap {gap}, held {held}, led {lead} s: turned {yaw}, missed by {miss}");
            (0..45).for_each(|_| hunt(&mut sim, false, true, lead));
            assert_eq!(sim.players[1].hp, sim.players[1].max_hp, "gap {gap}, held {held}, led {lead} s");
        }
    }

    #[test]
    fn a_dash_late_in_the_coil_slips_the_nose_and_the_full_lunge() {
        let held = 40;
        for (gap, late, lead) in [4.0, 5.0, 6.0].into_iter().flat_map(|gap| [3, 6, 9].into_iter().flat_map(move |late| [0.0, 0.2].map(|lead| (gap, late, lead)))) {
            let mut sim = rivals(gap);
            for tick in 0..held + 45 {
                let slipping = tick >= held - late;
                let nose = Vec2::from_angle(sim.players[0].heading);
                hunt(&mut sim, tick < held, slipping, lead);
                if tick == held {
                    let p = &sim.players[0];
                    assert!(p.strike_charge == 1.0 && p.burst_dir.dot(nose) > 0.999, "charged {}, nose {nose:?} but flew {:?}", p.strike_charge, p.burst_dir);
                }
            }
            let [p, q] = [0, 1].map(|i| &sim.players[i]);
            assert!(q.hp == q.max_hp && p.pos.x > q.pos.x, "gap {gap}, {late} ticks late, led {lead} s: cost {}, ended at {:?}", q.max_hp - q.hp, p.pos);
        }
    }

    #[test]
    fn an_overshoot_never_weighs_on_a_cell_that_steers_by_its_organs() {
        for mode in [GameMode::Ffa, GameMode::Teams, GameMode::Coop] {
            let swim = |ramming: f32, recovery: f32| {
                let mut sim = pool(0.0);
                sim.mode = mode;
                (sim.players[0].ramming, sim.players[0].recovery) = (ramming, recovery);
                sim.set_player_input(1, PlayerInput { move_x: 0.4, move_z: -1.0, ..Default::default() });
                wait(&mut sim, 0.5);
                let p = &sim.players[0];
                (p.pos, p.vel, p.heading)
            };
            assert_eq!(swim(1.0, 1.0), swim(0.0, 0.0), "{mode:?}");
        }
    }

    #[test]
    fn a_clean_hit_reloads_at_once() {
        for held in [1, 40] {
            let mut sim = rivals(5.0);
            strike(&mut sim, held);
            while !sim.events.iter().any(|e| e.kind == EVENT_PIERCE) {
                act(&mut sim, Vec2::ZERO, FAR, false, false);
            }
            let p = &sim.players[0];
            assert_eq!((p.lunge, p.burst_speed, p.lunge_cooldown, p.recovery, p.ramming), (0.0, 0.0, HIT_RELOAD, 0.0, 0.0));
        }
    }

    fn jab_into(charge: f32) -> (WorldSim, f32) {
        let mut sim = rivals(5.0);
        strike(&mut sim, 1);
        loop {
            assert!(sim.players[0].lunge > 0.0, "the jab never landed");
            sim.players[1].charge = charge;
            sim.set_player_input(2, PlayerInput { shock: charge > 0.0, free_move: true, ..Default::default() });
            sim.events.clear();
            act(&mut sim, Vec2::ZERO, FAR, false, false);
            if let Some(dealt) = pierced(&sim) {
                return (sim, dealt);
            }
        }
    }

    #[test]
    fn a_quick_jab_interrupts_a_charging_rival_and_staggers_them() {
        let cracked = |sim: &WorldSim| sim.events.iter().any(|e| e.kind == EVENT_CHITIN_CRACK);
        let (idle, plain) = jab_into(0.0);
        assert!((25.0..28.0).contains(&plain) && idle.players[1].stun == 0.0 && !cracked(&idle), "idle rival lost {plain}");
        let (mut sim, countered) = jab_into(0.5);
        let q = &sim.players[1];
        assert!(q.charge == 0.0 && q.was_charging && q.stun >= 0.30 && cracked(&sim), "charge {}, stun {}", q.charge, q.stun);
        assert!((30.0..33.5).contains(&countered) && countered > plain * 1.2, "idle {plain}, charging {countered}");
        for _ in 0..60 {
            act(&mut sim, Vec2::ZERO, FAR, false, false);
            assert!(sim.players[1].charge == 0.0 && sim.players[1].lunge == 0.0, "a held button wound up again after the interrupt");
        }
    }

    #[test]
    fn swimming_into_a_rival_without_a_strike_costs_nothing() {
        let mut sim = rivals(4.0);
        let hp = sim.players[1].hp;
        travel(&mut sim, 3.0, EAST, false);
        assert_eq!(sim.players[1].hp, hp);
    }

    #[test]
    fn free_movers_never_stay_glued_together() {
        let mut sim = duel(3.2);
        let mut glued = 0;
        for _ in 0..240 {
            for i in 0..2 {
                let toward = (sim.players[1 - i].pos - sim.players[i].pos).normalized();
                let aim = sim.players[1 - i].pos;
                sim.set_player_input(i as i32 + 1, PlayerInput { move_x: toward.x, move_z: toward.y, aim_x: aim.x, aim_z: aim.y, free_move: true, ..Default::default() });
            }
            sim.step(DT);
            glued = if sim.players[0].body.rubs(&sim.players[1].body) { glued + 1 } else { 0 };
            assert!(glued as f32 * DT <= FREE_CLINCH_SECONDS + 0.15, "glued for {} s", glued as f32 * DT);
        }
    }

    #[test]
    fn a_heavy_blade_breaks_through_a_light_one_from_either_seat() {
        for (held, heavy) in [([40, 1], 0), ([1, 40], 1)] {
            let sim = clash(held);
            let (h, l) = (&sim.players[heavy], &sim.players[1 - heavy]);
            let toward = (l.pos - h.pos).normalized();
            let chip = pierced(&sim).unwrap();
            assert!((15.0..20.0).contains(&chip) && h.hp == h.max_hp, "chip {chip}, heavy lost {}", h.max_hp - h.hp);
            assert!(l.stun >= BREAKTHROUGH_STUN && l.lunge == 0.0 && h.stun == 0.0 && h.recovery == 0.0 && h.ramming == 0.0);
            assert!(h.vel.dot(toward) > 0.0 && l.vel.dot(toward) > h.vel.dot(toward) + 5.0, "heavy {:?}, light {:?}", h.vel, l.vel);
        }
    }

    #[test]
    fn equal_blades_bounce_apart_unhurt() {
        for held in [[40, 40], [1, 1]] {
            let sim = clash(held);
            let [a, b] = [0, 1].map(|i| &sim.players[i]);
            assert!(sim.events.iter().any(|e| e.kind == EVENT_BLOCK_CLANG));
            assert_eq!([a, b].map(|p| (p.hp, p.lunge, p.burst_speed, p.stun, p.ramming)), [a, b].map(|p| (p.max_hp, 0.0, 0.0, 0.0, 0.0)));
            assert!(a.vel.x < -2.0 && b.vel.x > 2.0, "{:?} and {:?}", a.vel, b.vel);
        }
    }

    #[test]
    fn a_cell_stripped_of_every_organ_dies_in_peace() {
        let mut sim = pool(0.0);
        sim.players[0].organs.clear();
        sim.players[0].hp = 0.0;
        sim.step(DT);
        assert!(!sim.players[0].alive && organs(&sim) == 0 && sim.pickups.len() == DEATH_SCRAPS);
    }

    #[test]
    fn a_death_leaves_one_organ_and_two_scraps_and_heals_nobody() {
        let mut sim = rivals(6.0);
        (sim.players[0].hp, sim.players[1].hp) = (40.0, 0.0);
        (sim.players[1].last_attacker_peer, sim.players[1].aggro_timer) = (1, 1.0);
        sim.step_vitals(DT);
        let scraps: Vec<f32> = sim.pickups.iter().filter(|k| k.kind == PickupKind::Flesh).map(|k| k.value).collect();
        assert_eq!((organs(&sim), scraps), (1, vec![SCRAP_VALUE; DEATH_SCRAPS]));
        assert_eq!((sim.players[0].kills, sim.players[0].hp), (1, 40.0));
    }

    #[test]
    fn the_open_pond_revives_the_dead_with_starter_organs() {
        let mut sim = pool(0.0);
        let starter = |sim: &WorldSim| sim.players[0].organs.iter().map(|o| (o.kind, o.level)).eq([(OrganKind::Spike, 1), (OrganKind::Flagellum, 1)]);
        sim.players[0].attach_or_upgrade_organ(OrganKind::Armor, 1.5);
        sim.players[0].attach_or_upgrade_organ(OrganKind::Spike, 0.0);
        assert!(!starter(&sim));
        sim.players[0].hp = 0.0;
        wait(&mut sim, RESPAWN_SECONDS - 0.1);
        assert!(!sim.players[0].alive);
        wait(&mut sim, 0.2);
        let p = &sim.players[0];
        assert!(p.alive && p.hp == p.max_hp && starter(&sim), "{:?}", p.organs);
    }

    #[test]
    fn only_solid_hits_tear_flesh_and_no_bite_heals() {
        for (kind, charge) in [OrganKind::Spike, OrganKind::Mandible].into_iter().flat_map(|kind| [(kind, 0.0), (kind, 1.0)]) {
            let mut sim = rivals(2.0);
            sim.players[0].hp = 40.0;
            let weapon = OrganSlot::new(kind, 1, 0.0);
            let s = Strike { attacker: 0, victim: 1, slot: 0, kind: StrikeKind::Pierce, at: sim.players[1].pos, mount: 0.0, thrust: 9.0, closing_speed: 9.0, impact_energy: 0.0 };
            let Verdict::Landed(dealt) = sim.stab(&s, weapon, Origin::Blade(kind), 0.3 + 1.6 * charge, 1.0) else { panic!("{kind:?} must land") };
            let flesh: Vec<f32> = sim.pickups.iter().map(|k| k.value).collect();
            assert_eq!(dealt >= SOLID_HIT, charge == 1.0, "{kind:?} dealt {dealt}");
            assert_eq!(flesh, if charge == 1.0 { vec![dealt * FLESH_PER_DAMAGE] } else { Vec::new() });
            assert_eq!(sim.players[0].hp, 40.0);
        }
    }

    fn bout(rival_is_ai: bool) -> WorldSim {
        let mut sim = WorldSim::new(8, GameMode::Duel);
        sim.fluid.calm_water = true;
        sim.add_player(1, false, 1);
        sim.add_player(2, rival_is_ai, 2);
        sim.players.iter_mut().for_each(|p| p.grace = 0.0);
        sim
    }

    fn lose(sim: &mut WorldSim, idx: usize) {
        (sim.players[idx].hp, sim.players[idx].grace) = (0.0, 0.0);
        sim.step(DT);
        assert!(!sim.players[idx].alive);
        wait(sim, REMATCH_SECONDS + 2.0 * DT);
    }

    #[test]
    fn a_duel_death_scores_the_round_and_the_fourth_crowns_a_champion() {
        let mut sim = bout(true);
        for round in 1..BOUT_WINS {
            let grafts = sim.bout_loadouts[1].len();
            lose(&mut sim, 1);
            assert_eq!((sim.bout_scores, sim.bout_draft_peer, sim.bout_winner), ([round, 0], 0, 0));
            assert!(sim.bout_loadouts[1].len() == grafts + 1 && sim.players.iter().all(|p| p.alive));
        }
        lose(&mut sim, 1);
        wait(&mut sim, REMATCH_SECONDS * 2.0);
        assert_eq!((sim.bout_scores, sim.bout_winner), ([BOUT_WINS, 0], 1));
    }

    #[test]
    fn nobody_acts_while_a_human_loser_drafts() {
        let mut sim = bout(false);
        lose(&mut sim, 0);
        assert_eq!((sim.bout_scores, sim.bout_draft_peer), ([0, 1], 1));
        let dash = PlayerInput { move_z: -1.0, jet: true, free_move: true, ..Default::default() };
        sim.set_player_input(2, dash);
        sim.events.clear();
        wait(&mut sim, 0.5);
        assert!(sim.players[1].dash_timer == 0.0 && sim.events.iter().all(|e| e.kind != EVENT_DASH));
        assert!(sim.apply_bout_graft(1, 0, 1.3));
        sim.set_player_input(2, dash);
        sim.step(DT);
        assert!(sim.players[1].dash_timer > 0.0);
    }

    #[test]
    fn a_free_mover_never_chirps() {
        let chirps = |mode: GameMode, free_move: bool| {
            let mut sim = bout(false);
            sim.mode = mode;
            sim.set_player_input(1, PlayerInput { chirp: true, free_move, ..Default::default() });
            sim.events.clear();
            sim.step(DT);
            sim.events.iter().filter(|e| e.kind == EVENT_CHIRP).count()
        };
        for mode in [GameMode::Duel, GameMode::Ffa] {
            assert_eq!((chirps(mode, true), chirps(mode, false)), (0, 1));
        }
    }

    fn soak(sim: &mut WorldSim, puffs: usize, seconds: f32) {
        let p = &sim.players[0];
        let at = p.pos + Vec2::from_angle(p.heading + core::f32::consts::FRAC_PI_2);
        (0..puffs).for_each(|_| sim.puff(0, at, Vec2::ZERO, 1.0));
        (0..(seconds / DT).round() as usize).for_each(|_| sim.step_bombs(DT));
    }

    #[test]
    fn an_armed_cloud_burns_its_own_author_but_feeds_nobody() {
        for mode in [GameMode::Duel, GameMode::Ffa] {
            let mut sim = bout(false);
            sim.mode = mode;
            soak(&mut sim, 8, PUFF_ARMING - 2.0 * DT);
            assert_eq!(sim.players[0].hp, sim.players[0].max_hp, "a fresh puff must let its owner go");
            soak(&mut sim, 0, 0.5);
            let p = &sim.players[0];
            assert!(p.hp < p.max_hp * 0.95 && p.body.max_wound() > 0.03, "{} hp, {} deep", p.hp, p.body.max_wound());
            assert_eq!((p.ledger.dealt.iter().sum::<f32>(), p.kills), (0.0, 0));
        }
    }

    #[test]
    fn acid_lyses_a_bared_core_long_before_it_kills_a_whole_cell() {
        let survives = |crater: f32, plate: bool| {
            let mut sim = bout(false);
            let side = core::f32::consts::FRAC_PI_2;
            if plate {
                sim.players[0].attach_or_upgrade_organ(OrganKind::Armor, side);
                sim.players[0].organs.last_mut().unwrap().hp = 1e3;
            }
            sim.players[0].body.wound(side, crater);
            soak(&mut sim, 16, 1.5);
            assert_eq!(sim.players[0].body.max_wound() > crater, !plate);
            sim.players[0].mend(1.0);
            sim.step_vitals(DT);
            sim.players[0].alive
        };
        assert!(survives(0.0, false) && !survives(0.8, false) && survives(0.8, true));
    }

    #[test]
    fn acid_rots_an_open_wound_twice_as_fast_as_whole_membrane() {
        let side = core::f32::consts::FRAC_PI_2;
        let carved = |crater: f32| {
            let mut sim = bout(false);
            sim.players[0].body.wound(side, crater);
            let before = sim.players[0].body.wound_at(side);
            soak(&mut sim, 8, PUFF_ARMING + 0.2);
            let p = &sim.players[0];
            assert!(p.exposure[Harm::Venom as usize] > 0.0, "acid must leave the flesh soft");
            p.body.wound_at(side) - before
        };
        let (whole, open) = (carved(0.0), carved(0.25));
        assert!(whole > 0.0 && open > whole * 2.0, "whole membrane lost {whole}, open wound {open}");
    }

    fn armed(mut sim: WorldSim, organs: &[(OrganKind, f32)]) -> WorldSim {
        let p = &mut sim.players[0];
        p.organs = organs.iter().map(|&(kind, at)| OrganSlot::new(kind, 1, at)).collect();
        p.recompute_derived();
        p.regrow_body();
        sim
    }

    fn release(sim: &mut WorldSim, held: usize, wasd: Vec2, toward: Vec2) {
        let aim = sim.players[0].pos + toward * 60.0;
        (0..held).for_each(|_| act(sim, wasd, aim, false, true));
        act(sim, wasd, aim, false, false);
        assert!(sim.players[0].lunge > 0.0, "the strike never launched");
    }

    #[test]
    fn a_cell_without_a_blade_neither_coils_nor_launches() {
        let mut sim = armed(pool(0.0), &[(OrganKind::Flagellum, core::f32::consts::PI), (OrganKind::Armor, 0.0)]);
        let energy = sim.players[0].energy;
        for tick in 0..90 {
            act(&mut sim, Vec2::ZERO, FAR, false, tick % 45 < 40);
            let p = &sim.players[0];
            assert_eq!((p.charge, p.lunge, p.burst_speed, p.ramming), (0.0, 0.0, 0.0, 0.0), "tick {tick}");
        }
        let p = &sim.players[0];
        assert!(p.pos.len() < 0.1 && p.energy >= energy, "drifted to {:?}", p.pos);
        assert!(sim.events.iter().all(|e| e.kind != EVENT_DASH));
    }

    fn impale(organs: &[(OrganKind, f32)], held: usize, toward: Vec2) -> (f32, f32) {
        let mut sim = armed(rivals(0.0), organs);
        let rival = &mut sim.players[1];
        (rival.pos, rival.heading) = (toward * 5.0, toward.perp().angle());
        rival.regrow_body();
        let mut launched = None;
        for tick in 0..90 {
            act(&mut sim, Vec2::ZERO, toward * 60.0, false, tick < held);
            let p = &sim.players[0];
            if p.lunge > 0.0 && launched.is_none() {
                assert!(p.burst_dir.dot(toward) > 0.99, "{organs:?} held {held}: flew {:?} instead of {toward:?}", p.burst_dir);
                launched = Some(p.heading);
            }
            if let Some(dealt) = pierced(&sim) {
                return (dealt, launched.unwrap());
            }
        }
        panic!("{organs:?} held {held}: never impaled the rival, launched {launched:?}");
    }

    #[test]
    fn a_flank_or_tail_spike_whips_round_and_impales_whoever_is_under_the_cursor() {
        use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        let lances = [1, 40].map(|held| (held, cut(held, FRAC_PI_2)));
        for mount in [FRAC_PI_4, -FRAC_PI_4, FRAC_PI_2, -FRAC_PI_2] {
            for organs in [vec![(OrganKind::Spike, mount)], vec![(OrganKind::Spike, mount), (OrganKind::Armor, 0.0)]] {
                for (held, lance) in lances {
                    let (dealt, _) = impale(&organs, held, EAST);
                    assert!(dealt > lance * 0.9, "{organs:?} held {held}: {dealt} against a lance's {lance}");
                }
            }
        }
        impale(&[(OrganKind::Spike, PI)], 1, EAST);
    }

    #[test]
    fn of_two_flank_spikes_the_one_nearer_the_cursor_whips_onto_it() {
        use core::f32::consts::FRAC_PI_2;
        for (cursor, mount) in [(0.15, FRAC_PI_2), (-0.15, -FRAC_PI_2)] {
            for held in [1, 14, 40] {
                let (_, heading) = impale(&[FRAC_PI_2, -FRAC_PI_2].map(|at| (OrganKind::Spike, at)), held, Vec2::from_angle(cursor));
                assert!(wrap_angle(cursor - mount - heading).abs() < 0.25, "cursor {cursor} held {held}: nose at {heading}");
            }
        }
    }

    #[test]
    fn a_nose_spike_never_waits_to_line_up() {
        for bearing in [0.0, 1.5, core::f32::consts::PI] {
            let mut sim = armed(pool(0.0), &[(OrganKind::Spike, 0.0)]);
            let launch = (0..30).find(|&tick| {
                act(&mut sim, Vec2::ZERO, Vec2::from_angle(bearing) * 60.0, false, tick == 0);
                sim.players[0].lunge > 0.0
            });
            assert_eq!(launch, Some(6), "cursor at {bearing}");
        }
    }

    #[test]
    fn the_blade_nearest_the_cursor_strikes_along_its_own_mount_whatever_wasd_says() {
        use core::f32::consts::{FRAC_PI_2, PI};
        for (mounts, cursor, mount) in [
            ([FRAC_PI_2, -FRAC_PI_2], 0.15, FRAC_PI_2),
            ([FRAC_PI_2, -FRAC_PI_2], -0.15, -FRAC_PI_2),
            ([0.0, PI], 0.0, 0.0),
            ([0.0, PI], PI, PI),
        ] {
            for wasd in [Vec2::ZERO, Vec2::from_angle(mount), -Vec2::from_angle(mount)] {
                let mut sim = armed(pool(0.0), &mounts.map(|at| (OrganKind::Spike, at)));
                release(&mut sim, 20, wasd, Vec2::from_angle(cursor));
                let p = &sim.players[0];
                let course = Vec2::from_angle(p.heading + mount);
                assert!(p.burst_dir.dot(course) > 0.99 && p.vel.dot(course) > 10.0, "cursor {cursor}, {wasd:?} flew {:?} at {:?}", p.burst_dir, p.vel);
            }
        }
    }

    #[test]
    fn bleeding_widens_a_wound_but_never_kills_or_revives() {
        let mut sim = pool(0.0);
        let p = &mut sim.players[0];
        p.body.wound(0.0, 0.3);
        p.bleeding = 500.0;
        for _ in 0..3600 {
            sim.fester(0, DT);
            sim.step_vitals(DT);
            assert!(sim.players[0].alive && sim.players[0].hp >= LAST_BREATH);
        }
        let p = &mut sim.players[0];
        assert_eq!(p.hp, LAST_BREATH);
        assert!((0.4..=DEEPEST_BLEED + 1e-4).contains(&p.body.max_wound()), "{} deep", p.body.max_wound());
        (p.hp, p.bleeding) = (0.0, 50.0);
        sim.fester(0, DT);
        assert_eq!(sim.players[0].hp, 0.0);
    }

    #[test]
    fn a_slain_king_spills_a_royal_bounty_and_offers_the_slayer_a_mutation() {
        for crowned in [false, true] {
            let mut sim = rivals(6.0);
            sim.players[1].kills = u16::from(crowned);
            (sim.players[1].hp, sim.players[1].last_attacker_peer, sim.players[1].aggro_timer) = (0.0, 1, 1.0);
            sim.step_vitals(DT);
            let royal = sim.pickups.iter().filter(|k| k.kind == PickupKind::Flesh && k.value == ROYAL_SCRAP_VALUE).count();
            assert_eq!((royal, sim.players[0].genome.offer.is_some()), (if crowned { ROYAL_SCRAPS } else { 0 }, crowned));
        }
    }
}
