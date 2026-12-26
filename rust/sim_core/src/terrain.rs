use crate::combat::{Harm, LAYER_REACH};
use crate::hit::{Blow, Origin, Verdict};
use crate::types::*;
use crate::world::*;

const FRICTION: f32 = 1.1;
const CRUSH_SPEED: f32 = 4.2;
const CRUSH_DAMAGE: f32 = 1.7;
const CRUSH_RELOAD: f32 = 0.8;
const SLAM_SPEED: f32 = 5.8;
const SLAM_DAMAGE: f32 = 2.2;
const SLAM_STUN: f32 = 0.35;
const KNOCKED_AGGRO: f32 = 6.0;
const RIM_TOUCH: f32 = 0.02;
const RESTITUTION: f32 = 0.25;
const MAX_SPIN: f32 = 3.5;
const RIND_GRIP: f32 = 0.45;
const SPILL_SPEED: f32 = 4.5;
const SPILL_VALUE: f32 = 3.0;
const SHELLS: usize = 7;
const SHELL_REGROWTH_TICKS: u64 = 900;
const HEAL_TICKS: u64 = 960;
const HEAL_CAP: usize = 3;
const HEAL_VALUE: f32 = 10.0;
const HEAL_DRIFT: f32 = 2.0;
const RUSTLE_RELOAD: f32 = 24.0;
pub const MAT_VISCOSITY: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ObstacleKind {
    Grain,
    Frustule,
    Mat,
}

impl ObstacleKind {
    pub const ALL: [Self; 3] = [Self::Grain, Self::Frustule, Self::Mat];
}

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub kind: ObstacleKind,
    pub pos: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub angle: f32,
    pub spin: f32,
    pub radius: f32,
    pub hp: f32,
    pub seed: f32,
    pub last_mover: i32,
    pub crush_cooldown: f32,
    pub last_hit_dir: Vec2,
}

impl Obstacle {
    pub fn new(kind: ObstacleKind, pos: Vec2, y: f32, radius: f32, seed: f32) -> Self {
        let hp = Self::toughness(kind, radius);
        Self { kind, pos, y, vel: Vec2::ZERO, angle: seed * 6.283, spin: 0.0, radius, hp, seed, last_mover: 0, crush_cooldown: 0.0, last_hit_dir: Vec2::ZERO }
    }

    fn toughness(kind: ObstacleKind, radius: f32) -> f32 {
        if kind == ObstacleKind::Frustule { 34.0 + radius * 16.0 } else { f32::MAX }
    }

    pub fn integrity(&self) -> f32 {
        self.hp / Self::toughness(self.kind, self.radius)
    }

    pub fn solid(&self) -> bool {
        self.kind != ObstacleKind::Mat
    }

    pub fn mass(&self) -> f32 {
        match self.kind {
            ObstacleKind::Grain => 900.0,
            ObstacleKind::Frustule => 5.0 * self.radius * self.radius,
            ObstacleKind::Mat => f32::MAX,
        }
    }

    pub fn shove(&mut self, impulse: Vec2, mover: i32) {
        self.vel += impulse * (1.0 / self.mass());
        self.last_mover = mover;
    }

    fn roll(&mut self, tangent: Vec2, impulse: f32) {
        self.vel += tangent * (impulse / self.mass());
        self.spin = (self.spin + 2.0 * impulse / (self.mass() * self.radius)).clamp(-MAX_SPIN, MAX_SPIN);
    }
}

fn slam_damage(closing: f32) -> f32 {
    (closing - SLAM_SPEED * 0.6) * SLAM_DAMAGE
}

impl WorldSim {
    pub(crate) fn scatter_obstacles(&mut self) {
        for (kind, count) in [(ObstacleKind::Mat, 6), (ObstacleKind::Grain, 6), (ObstacleKind::Frustule, SHELLS)] {
            for _ in 0..count {
                self.place_obstacle(kind, DepthLayer::Pelagic.y_height());
            }
        }
    }

    pub(crate) fn place_obstacle(&mut self, kind: ObstacleKind, y: f32) {
        let radius = match kind {
            ObstacleKind::Grain => self.rng.range(2.2, 4.2),
            ObstacleKind::Frustule => self.rng.range(1.1, 2.0),
            ObstacleKind::Mat => self.rng.range(4.0, 5.6),
        };
        for _ in 0..64 {
            let pos = Vec2::from_angle(self.rng.range(0.0, core::f32::consts::TAU)) * self.rng.range(9.0, self.arena_radius - 6.0);
            let clear = |at: Vec2, room: f32| (pos - at).len() > radius + room;
            let free = self.obstacles.iter().filter(|o| (o.y - y).abs() < LAYER_REACH).all(|o| clear(o.pos, o.radius + 3.5))
                && self.players.iter().all(|p| clear(p.pos, 7.0));
            if free {
                let seed = self.rng.next_f32();
                self.obstacles.push(Obstacle::new(kind, pos, y, radius, seed));
                return;
            }
        }
    }

    pub(crate) fn chip(&mut self, i: usize, damage: f32, from: Vec2) {
        let o = &mut self.obstacles[i];
        o.last_hit_dir = (from - o.pos).normalized();
        if o.kind == ObstacleKind::Frustule {
            o.hp -= damage;
        }
    }

    pub(crate) fn step_obstacles(&mut self, dt: f32) {
        let keep = (-FRICTION * dt).exp();
        let mut solid_buf = [(Vec2::ZERO, 0.0_f32, Vec2::ZERO, 0.0_f32); 32];
        let mut solid_len = 0usize;
        let mut extra_solids: Vec<(Vec2, f32, Vec2, f32)> = Vec::new();
        let mut any_shattered = false;
        let mut shells = 0usize;

        for i in 0..self.obstacles.len() {
            let o = &mut self.obstacles[i];
            o.crush_cooldown = (o.crush_cooldown - dt).max(0.0);
            if !o.solid() {
                self.rustle(i);
                continue;
            }
            if o.vel != Vec2::ZERO || o.spin != 0.0 {
                o.vel = o.vel * keep;
                if o.vel.len_sq() < 1e-10 {
                    o.vel = Vec2::ZERO;
                }
                o.spin = (o.spin * keep).clamp(-MAX_SPIN, MAX_SPIN);
                if o.spin.abs() < 1e-5 {
                    o.spin = 0.0;
                }
                o.pos += o.vel * dt;
                o.angle = wrap_angle(o.angle + o.spin * dt);
                let limit = self.arena_radius - o.radius;
                if o.pos.len_sq() > limit * limit {
                    let out = o.pos.normalized();
                    o.pos = out * limit;
                    o.vel += out * (-1.5 * o.vel.dot(out).max(0.0));
                }
            }
            self.part_obstacles(i);
            self.press_cells(i);
            let o = self.obstacles[i];
            if o.hp <= 0.0 {
                any_shattered = true;
            }
            if o.kind == ObstacleKind::Frustule {
                shells += 1;
            }
            let entry = (o.pos, o.y, o.vel, o.radius);
            if solid_len < solid_buf.len() {
                solid_buf[solid_len] = entry;
                solid_len += 1;
            } else {
                extra_solids.push(entry);
            }
        }
        if solid_len > 0 {
            self.press_all_drifters(&solid_buf[..solid_len], &extra_solids);
        }
        self.press_rim();
        if any_shattered {
            let mut shattered = Vec::new();
            let mut write = 0;
            for read in 0..self.obstacles.len() {
                let o = self.obstacles[read];
                if o.hp <= 0.0 {
                    if o.kind == ObstacleKind::Frustule {
                        shells = shells.saturating_sub(1);
                    }
                    shattered.push(o);
                } else {
                    self.obstacles[write] = o;
                    write += 1;
                }
            }
            self.obstacles.truncate(write);
            for o in shattered {
                let breach = o.last_hit_dir.angle();
                self.events.push(SimEvent::at(EVENT_SHATTER, o.pos + o.last_hit_dir * (o.radius * 0.7), o.y, o.radius, breach));
                let out = Vec2::from_angle(breach);
                self.spawn_flesh(o.pos + out * (o.radius * 0.8), o.y, o.vel + out * SPILL_SPEED, SPILL_VALUE);
            }
        }
        if self.mode != GameMode::Duel && shells < SHELLS && self.tick % SHELL_REGROWTH_TICKS == 0 {
            self.place_obstacle(ObstacleKind::Frustule, DepthLayer::Pelagic.y_height());
        }
        if self.tick % HEAL_TICKS == 0 {
            let mat_count = self.obstacles.iter().filter(|o| o.kind == ObstacleKind::Mat).count();
            if mat_count > 0 {
                let pick = self.rng.usize(mat_count);
                if let Some(mat) = self.obstacles.iter().enumerate().filter(|(_, o)| o.kind == ObstacleKind::Mat).nth(pick).map(|(idx, _)| idx) {
                    self.shed_heal(mat);
                }
            }
        }
    }

    fn rustle(&mut self, i: usize) {
        let o = self.obstacles[i];
        if o.crush_cooldown > 0.0 {
            return;
        }
        let r2 = o.radius * o.radius;
        let rushed = self.players.iter().any(|p| {
            p.alive && (p.dash_timer > 0.0 || p.lunge > 0.0) && (p.y - o.y).abs() < LAYER_REACH && (p.pos - o.pos).len_sq() < r2
        });
        if rushed && self.shed_heal(i) {
            self.obstacles[i].crush_cooldown = RUSTLE_RELOAD;
        }
    }

    fn shed_heal(&mut self, mat: usize) -> bool {
        if self.pickups.iter().filter(|k| k.kind == PickupKind::Heal).count() >= HEAL_CAP {
            return false;
        }
        let o = self.obstacles[mat];
        let out = Vec2::from_angle(self.rng.range(0.0, core::f32::consts::TAU));
        self.spawn_pickup(PickupKind::Heal, OrganKind::Flagellum, o.pos + out * (o.radius * 0.8), o.y, out * HEAL_DRIFT, HEAL_VALUE).is_some()
    }

    fn part_obstacles(&mut self, i: usize) {
        for j in i + 1..self.obstacles.len() {
            let (left, right) = self.obstacles.split_at_mut(j);
            let (a, b) = (&mut left[i], &mut right[0]);
            if !b.solid() || (a.y - b.y).abs() > LAYER_REACH {
                continue;
            }
            let gap = b.pos - a.pos;
            let sum = a.radius + b.radius;
            let d2 = gap.len_sq();
            if d2 >= sum * sum {
                continue;
            }
            let dist = d2.sqrt();
            let overlap = sum - dist;
            let normal = if dist > 1e-6 { gap * (1.0 / dist) } else { Vec2::new(1.0, 0.0) };
            let (wa, wb) = (1.0 / a.mass(), 1.0 / b.mass());
            let inv_w = 1.0 / (wa + wb);
            a.pos += normal * (-overlap * wa * inv_w);
            b.pos += normal * (overlap * wb * inv_w);
            let closing = (a.vel - b.vel).dot(normal);
            if closing > 0.0 {
                let impulse = closing * 1.5 * inv_w;
                a.vel += normal * (-impulse * wa);
                b.vel += normal * (impulse * wb);
            }
        }
    }

    fn press_cells(&mut self, i: usize) {
        for idx in 0..self.players.len() {
            let o = self.obstacles[i];
            let p = &mut self.players[idx];
            if !p.alive || (p.y - o.y).abs() > LAYER_REACH {
                continue;
            }
            let limit = p.body.reach() + o.radius;
            if (p.pos - o.pos).len_sq() > limit * limit {
                continue;
            }
            let Some(contact) = p.body.meet_disc(o.pos, o.radius, o.vel, 1.0 / o.mass(), RESTITUTION) else { continue };
            let tangent = contact.normal.perp();
            let slip = contact.slide - o.spin * o.radius;
            let grip = RIND_GRIP * contact.impulse.len();
            let rub = (slip / (p.body.inverse_mass_at(contact.at, tangent) + 3.0 / o.mass())).clamp(-grip, grip);
            p.body.apply_impulse(contact.at, tangent * -rub);
            p.follow_body();
            p.pos = p.body.com;
            let (peer, sharp, before) = (p.peer_id, contact.blade, p.vel);
            let o = &mut self.obstacles[i];
            o.vel += contact.impulse * (-1.0 / o.mass());
            o.roll(tangent, rub);
            let thrown = o.vel.len_sq() > (CRUSH_SPEED * 0.8) * (CRUSH_SPEED * 0.8) && o.last_mover != peer;
            let mover = o.last_mover;
            if !thrown {
                o.last_mover = peer;
            }
            if contact.closing < CRUSH_SPEED || o.crush_cooldown > 0.0 {
                continue;
            }
            let at = contact.at;
            if thrown {
                let damage = (contact.closing - CRUSH_SPEED * 0.5) * CRUSH_DAMAGE * (o.radius * 0.7).min(1.5);
                self.obstacles[i].crush_cooldown = CRUSH_RELOAD;
                self.events.push(SimEvent::at(EVENT_CRUSH, at, self.players[idx].y, damage, contact.normal.angle()));
                match self.players.iter().position(|p| p.peer_id == mover) {
                    Some(thrower) if !self.are_friends(thrower, idx) => {
                        self.slam(thrower, idx, damage, at);
                    }
                    _ => {}
                }
                continue;
            }
            if sharp.is_some() {
                self.obstacles[i].crush_cooldown = 0.35;
                self.chip(i, contact.closing * 2.0, at);
                self.events.push(SimEvent::at(EVENT_BLOCK_CLANG, at, self.players[idx].y, contact.closing / 9.0, 0.0));
            }
            let slammed = contact.closing > SLAM_SPEED && before.len_sq() < contact.closing * contact.closing;
            if let (true, Some(bully)) = (slammed, self.knocker(idx)) {
                self.obstacles[i].crush_cooldown = CRUSH_RELOAD;
                let damage = slam_damage(contact.closing);
                self.slam(bully, idx, damage, at);
                self.events.push(SimEvent::at(EVENT_CRUSH, at, self.players[idx].y, damage, contact.normal.angle()));
            }
        }
    }

    fn press_rim(&mut self) {
        let rim = self.arena_radius - RIM_TOUCH;
        for idx in 0..self.players.len() {
            let p = &self.players[idx];
            if !p.alive {
                continue;
            }
            let safe = rim - p.body.reach();
            if safe > 0.0 && p.pos.len_sq() < safe * safe {
                continue;
            }
            let Some(at) = p.body.nodes.iter().map(|n| n.pos).max_by(|a, b| a.len_sq().total_cmp(&b.len_sq())) else { continue };
            if at.len_sq() < rim * rim {
                continue;
            }
            let out = at.normalized();
            let closing = p.vel.dot(out);
            if closing < SLAM_SPEED {
                continue;
            }
            let Some(bully) = self.knocker(idx) else { continue };
            let damage = slam_damage(closing);
            if self.slam(bully, idx, damage, at) {
                self.events.push(SimEvent::at(EVENT_CRUSH, at, self.players[idx].y, damage, (-out).angle()));
            }
        }
    }

    fn knocker(&self, idx: usize) -> Option<usize> {
        let p = &self.players[idx];
        let knocked = p.aggro_timer > KNOCKED_AGGRO && p.dash_timer <= 0.0 && p.lunge <= 0.0;
        self.players.iter().position(|q| knocked && q.peer_id == p.last_attacker_peer)
    }

    fn slam(&mut self, attacker: usize, victim: usize, force: f32, at: Vec2) -> bool {
        let landed = self.deliver(Blow { attacker, victim, origin: Origin::Slam, harm: Harm::Crush, force, at }) != Verdict::Ignored;
        if landed {
            let p = &mut self.players[victim];
            p.stun = p.stun.max(SLAM_STUN);
        }
        landed
    }

    fn press_all_drifters(&mut self, solids: &[(Vec2, f32, Vec2, f32)], extra: &[(Vec2, f32, Vec2, f32)]) {
        #[inline]
        fn expel_against(pos: &mut Vec2, vel: &mut Vec2, y: f32, radius: f32, list: &[(Vec2, f32, Vec2, f32)]) {
            for &(opos, oy, ovel, orad) in list {
                let gap = *pos - opos;
                let limit = orad + radius;
                let d2 = gap.len_sq();
                if d2 > limit * limit || (y - oy).abs() > LAYER_REACH {
                    continue;
                }
                let normal = if d2 > 1e-12 { gap * (1.0 / d2.sqrt()) } else { Vec2::new(1.0, 0.0) };
                *pos = opos + normal * limit;
                *vel += normal * (ovel - *vel).dot(normal).max(0.0);
            }
        }
        for m in self.primitives.iter_mut() {
            if m.active && m.captor == 0 {
                let r = m.radius * 0.8;
                expel_against(&mut m.pos, &mut m.vel, m.y, r, solids);
                if !extra.is_empty() {
                    expel_against(&mut m.pos, &mut m.vel, m.y, r, extra);
                }
            }
        }
        for k in self.pickups.iter_mut() {
            if k.captor == 0 {
                expel_against(&mut k.pos, &mut k.vel, k.y, 0.2, solids);
                if !extra.is_empty() {
                    expel_against(&mut k.pos, &mut k.vel, k.y, 0.2, extra);
                }
            }
        }
        for b in &mut self.bombs {
            expel_against(&mut b.pos, &mut b.vel, b.y, 0.1, solids);
            if !extra.is_empty() {
                expel_against(&mut b.pos, &mut b.vel, b.y, 0.1, extra);
            }
        }
    }

    pub(crate) fn hide_cells(&mut self) {
        for p in &mut self.players {
            let inside = self.obstacles.iter().any(|o| {
                if o.solid() || (o.y - p.y).abs() >= LAYER_REACH {
                    return false;
                }
                let r = (o.radius - 0.4).max(0.0);
                (o.pos - p.pos).len_sq() < r * r
            });
            p.hidden = inside && p.hit_flash < 0.2 && p.boss.is_none();
            if p.hidden {
                p.ambush = AMBUSH_SECONDS;
            }
        }
    }
}

const AMBUSH_SECONDS: f32 = 1.4;

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const EAST: Vec2 = Vec2 { x: 1.0, y: 0.0 };
    const TOUCH: f32 = 0.3;

    fn still() -> PlayerInput {
        PlayerInput { aim_x: 90.0, free_move: true, ..Default::default() }
    }

    fn crash(rim: bool, knock: f32, burst: PlayerInput) -> (f32, f32, f32) {
        let mut sim = WorldSim::new(11, GameMode::Ffa);
        sim.banish_wilds();
        sim.obstacles.clear();
        let y = DepthLayer::Pelagic.y_height();
        let (wall, runway) = if rim { (sim.arena_radius, 3.0) } else { (13.0, 4.0) };
        for (peer, at) in [(1, EAST * (wall - runway)), (2, Vec2::new(0.0, 20.0))] {
            sim.add_player(peer, false, peer as u8);
            let p = sim.players.last_mut().unwrap();
            (p.pos, p.heading, p.depth, p.y, p.grace) = (at, 0.0, DepthLayer::Pelagic, y, 0.0);
            p.organs.retain(|o| o.kind == OrganKind::Spike);
            p.recompute_derived();
            p.regrow_body();
        }
        if !rim {
            sim.obstacles.push(Obstacle::new(ObstacleKind::Grain, EAST * (wall + 3.0), y, 3.0, 0.3));
        }
        sim.harm(0, 1, 1.0, Harm::Blast);
        let p = &mut sim.players[0];
        p.shove(EAST * (knock * p.body.mass));
        let taken = p.ledger.taken;
        let (mut impact, mut stun) = (None, 0.0_f32);
        for tick in 0..40 {
            sim.set_player_input(1, if tick == 0 { burst } else { still() });
            let p = &sim.players[0];
            let tips = p.body.rods.iter().filter(|_| !rim).map(|rod| crate::body::span(&p.body, rod).1.x);
            let front = p.body.nodes.iter().map(|n| n.pos.x).chain(tips).fold(f32::MIN, f32::max);
            if impact.is_none() && front + p.vel.x * DT > wall - TOUCH {
                impact = Some(p.vel.x);
            }
            sim.step(DT);
            stun = stun.max(sim.players[0].stun);
        }
        (impact.unwrap(), sim.players[0].ledger.taken - taken, stun)
    }

    #[test]
    fn only_a_knock_slams_a_cell_never_its_own_dash_or_lunge() {
        for rim in [false, true] {
            for burst in [PlayerInput { jet: true, ..still() }, PlayerInput { shock: true, ..still() }] {
                let (impact, lost, stun) = crash(rim, 0.0, burst);
                assert!(impact > 15.0 && lost == 0.0 && stun == 0.0, "rim {rim}, dash {}: {impact} u/s cost {lost} hp, stun {stun}", burst.jet);
            }
            let (impact, lost, stun) = crash(rim, 18.0, still());
            assert!(impact > SLAM_SPEED && lost > 10.0 && stun == SLAM_STUN, "rim {rim}, knocked: {impact} u/s cost {lost} hp, stun {stun}");
        }
    }

    fn pond(mode: GameMode, obstacle: Obstacle) -> WorldSim {
        let mut sim = WorldSim::new(7, mode);
        sim.banish_wilds();
        sim.obstacles = vec![obstacle];
        sim.tick = 1;
        sim
    }

    fn stone(kind: ObstacleKind, pos: Vec2, radius: f32) -> Obstacle {
        Obstacle::new(kind, pos, DepthLayer::Pelagic.y_height(), radius, 0.3)
    }

    fn heals(sim: &WorldSim) -> Vec<&Pickup> {
        sim.pickups.iter().filter(|k| k.kind == PickupKind::Heal).collect()
    }

    #[test]
    fn an_open_pond_scatters_every_obstacle_on_one_layer_inside_the_rim() {
        for seed in 1..200 {
            let sim = WorldSim::new(seed, GameMode::Ffa);
            let count = |kind| sim.obstacles.iter().filter(|o| o.kind == kind).count();
            assert_eq!(ObstacleKind::ALL.map(count), [6, 7, 6], "seed {seed}");
            for o in &sim.obstacles {
                assert!(o.y == DepthLayer::Pelagic.y_height() && o.pos.len() + o.radius < sim.arena_radius, "seed {seed}: {o:?}");
            }
        }
    }

    #[test]
    fn a_shattered_rock_drops_one_small_flesh_chunk_in_every_mode() {
        for mode in [GameMode::Ffa, GameMode::Teams, GameMode::Coop, GameMode::Duel] {
            let at = EAST * 10.0;
            let mut sim = pond(mode, stone(ObstacleKind::Frustule, at, 1.6));
            sim.chip(0, 1000.0, at + EAST);
            sim.step_obstacles(DT);
            assert!(sim.obstacles.is_empty() && sim.bombs.is_empty());
            assert!(sim.pickups.iter().map(|k| (k.kind, k.value)).eq([(PickupKind::Flesh, 3.0)]), "{mode:?}");
            assert!(sim.pickups.iter().all(|k| k.vel.dot(EAST) > 0.0));
        }
    }

    #[test]
    fn broken_rocks_regrow_on_the_open_layer_up_to_seven() {
        let mut sim = pond(GameMode::Ffa, stone(ObstacleKind::Frustule, EAST * 10.0, 1.6));
        for _ in 0..20 {
            sim.tick = SHELL_REGROWTH_TICKS;
            sim.step_obstacles(DT);
        }
        assert_eq!(sim.obstacles.len(), SHELLS);
        assert!(sim.obstacles.iter().all(|o| o.kind == ObstacleKind::Frustule && o.y == DepthLayer::Pelagic.y_height()));
    }

    #[test]
    fn grass_sheds_a_heal_every_sixteen_seconds_that_drifts_out_and_never_exceeds_the_cap() {
        for radius in [4.0, 5.6] {
            let at = EAST * 15.0;
            let mut sim = pond(GameMode::Ffa, stone(ObstacleKind::Mat, at, radius));
            sim.fluid.calm_water = true;
            sim.step_obstacles(DT);
            assert!(sim.pickups.is_empty());
            sim.tick = HEAL_TICKS;
            sim.step_obstacles(DT);
            let [orb] = heals(&sim)[..] else { panic!("one heal must drop") };
            assert!(orb.value == 10.0 && (orb.pos - at).len() < radius);
            (0..240).for_each(|_| sim.step_pickups(DT));
            assert!((heals(&sim)[0].pos - at).len() > radius);
            (0..20).for_each(|_| sim.step_obstacles(DT));
            assert_eq!(heals(&sim).len(), HEAL_CAP);
        }
    }

    #[test]
    fn rushing_through_grass_pops_one_heal_per_cooldown() {
        let rush = |dash: f32, lunge: f32, at: Vec2| {
            let mut sim = pond(GameMode::Ffa, stone(ObstacleKind::Mat, Vec2::ZERO, 5.0));
            sim.add_player(1, false, 1);
            sim.obstacles = vec![stone(ObstacleKind::Mat, Vec2::ZERO, 5.0)];
            let p = &mut sim.players[0];
            (p.pos, p.dash_timer, p.lunge) = (at, dash, lunge);
            sim
        };
        for (dash, lunge) in [(0.2, 0.0), (0.0, 0.2)] {
            let mut sim = rush(dash, lunge, Vec2::ZERO);
            (0..1430).for_each(|_| sim.step_obstacles(DT));
            assert_eq!(heals(&sim).len(), 1);
            (0..20).for_each(|_| sim.step_obstacles(DT));
            assert_eq!(heals(&sim).len(), 2);
        }
        for mut idle in [rush(0.0, 0.0, Vec2::ZERO), rush(0.2, 0.2, EAST * 6.0)] {
            idle.step_obstacles(DT);
            assert!(heals(&idle).is_empty());
        }
    }

    #[test]
    fn rocks_flung_at_the_rim_stay_inside_the_pond() {
        for kind in [ObstacleKind::Grain, ObstacleKind::Frustule] {
            let mut sim = pond(GameMode::Ffa, stone(kind, EAST * 30.0, 2.0));
            sim.obstacles[0].vel = EAST * 60.0;
            let limit = sim.arena_radius - 2.0;
            let mut farthest = 0.0_f32;
            for _ in 0..120 {
                sim.step_obstacles(DT);
                farthest = farthest.max(sim.obstacles[0].pos.len());
            }
            assert!((farthest - limit).abs() < 1e-3 && sim.obstacles[0].vel.dot(EAST) <= 0.0, "{kind:?} reached {farthest} of {limit}");
        }
    }
}
