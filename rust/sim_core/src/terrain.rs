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
const SPILL_ARC: f32 = 0.32;
const SPILL_SPEED: f32 = 4.5;
const CORE_PUFFS: usize = 6;
const CORE_PUFF_SECONDS: f32 = 5.2;
const CORE_COIL_VALUE: f32 = 7.0;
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
        for layer in 0..3 {
            let y = DepthLayer::from_u8(layer).y_height();
            let set = [(ObstacleKind::Grain, 4), (ObstacleKind::Frustule, 5), (ObstacleKind::Mat, 3)];
            for (kind, count) in set {
                for _ in 0..count {
                    self.place_obstacle(kind, y);
                }
            }
        }
    }

    pub(crate) fn place_obstacle(&mut self, kind: ObstacleKind, y: f32) {
        let radius = match kind {
            ObstacleKind::Grain => self.rng.range(2.2, 4.2),
            ObstacleKind::Frustule => self.rng.range(1.1, 2.0),
            ObstacleKind::Mat => self.rng.range(4.0, 5.6),
        };
        for _ in 0..24 {
            let pos = Vec2::from_angle(self.rng.range(0.0, core::f32::consts::TAU)) * self.rng.range(9.0, INITIAL_ARENA_RADIUS - 7.0);
            let clear = |at: Vec2, room: f32| (pos - at).len() > radius + room;
            let free = self.obstacles.iter().filter(|o| (o.y - y).abs() < LAYER_REACH).all(|o| clear(o.pos, o.radius + 3.5))
                && upwellings().into_iter().all(|at| clear(at, UPWELLING_RADIUS + 1.5))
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
        for i in 0..self.obstacles.len() {
            let o = &mut self.obstacles[i];
            if !o.solid() {
                continue;
            }
            o.crush_cooldown = (o.crush_cooldown - dt).max(0.0);
            let keep = (-FRICTION * dt).exp();
            o.vel = o.vel * keep;
            o.spin = (o.spin * keep).clamp(-MAX_SPIN, MAX_SPIN);
            o.pos += o.vel * dt;
            o.angle = wrap_angle(o.angle + o.spin * dt);
            let limit = self.arena_radius - o.radius;
            if o.pos.len() > limit {
                let out = o.pos.normalized();
                o.pos = out * limit;
                o.vel += out * (-1.5 * o.vel.dot(out).max(0.0));
            }
            self.part_obstacles(i);
            self.press_cells(i);
            self.press_drifters(i);
        }
        self.press_rim();
        let shattered: Vec<Obstacle> = self.obstacles.iter().copied().filter(|o| o.hp <= 0.0).collect();
        self.obstacles.retain(|o| o.hp > 0.0);
        for o in shattered {
            let breach = o.last_hit_dir.angle();
            self.events.push(SimEvent::at(EVENT_SHATTER, o.pos + o.last_hit_dir * (o.radius * 0.7), o.y, o.radius, breach));
            for k in 0..5 {
                let out = Vec2::from_angle(breach + (k as f32 - 2.0) * SPILL_ARC);
                self.spawn_flesh(o.pos + out * (o.radius * 0.8), o.y, o.vel + out * SPILL_SPEED, 4.5);
            }
            if self.mode == GameMode::Duel {
                self.spill_core(&o);
            }
        }
        let shells = self.obstacles.iter().filter(|o| o.kind == ObstacleKind::Frustule).count();
        if self.mode != GameMode::Duel && shells < 11 && self.tick % 900 == 0 {
            let layer = self.rng.usize(3) as u8;
            self.place_obstacle(ObstacleKind::Frustule, DepthLayer::from_u8(layer).y_height());
        }
    }

    fn spill_core(&mut self, shell: &Obstacle) {
        if shell.pos.x <= 0.0 {
            self.spawn_pickup(PickupKind::TornOrgan, OrganKind::Shock, shell.pos, shell.y, shell.vel, CORE_COIL_VALUE);
            return;
        }
        for k in 0..CORE_PUFFS {
            let out = Vec2::from_angle(k as f32 * core::f32::consts::TAU / CORE_PUFFS as f32);
            self.bombs.push(SporeBomb {
                active: true,
                owner_peer: 0,
                pos: shell.pos + out * (shell.radius * 0.8),
                y: shell.y,
                vel: shell.vel + out * SPILL_SPEED,
                radius: 0.34,
                max_radius: 1.72,
                damage: 4.095,
                ttl: CORE_PUFF_SECONDS,
                max_ttl: CORE_PUFF_SECONDS,
            });
        }
        self.events.push(SimEvent::at(EVENT_ACID_BURST, shell.pos, shell.y, 0.0, 1.0));
    }

    fn part_obstacles(&mut self, i: usize) {
        for j in i + 1..self.obstacles.len() {
            let (left, right) = self.obstacles.split_at_mut(j);
            let (a, b) = (&mut left[i], &mut right[0]);
            let gap = b.pos - a.pos;
            let overlap = a.radius + b.radius - gap.len();
            if !b.solid() || (a.y - b.y).abs() > LAYER_REACH || overlap <= 0.0 {
                continue;
            }
            let normal = gap.normalized();
            let (wa, wb) = (1.0 / a.mass(), 1.0 / b.mass());
            a.pos += normal * (-overlap * wa / (wa + wb));
            b.pos += normal * (overlap * wb / (wa + wb));
            let closing = (a.vel - b.vel).dot(normal);
            if closing > 0.0 {
                let impulse = closing * 1.5 / (wa + wb);
                a.vel += normal * (-impulse * wa);
                b.vel += normal * (impulse * wb);
            }
        }
    }

    fn press_cells(&mut self, i: usize) {
        for idx in 0..self.players.len() {
            let o = self.obstacles[i];
            let p = &mut self.players[idx];
            if !p.alive || (p.y - o.y).abs() > LAYER_REACH || (p.pos - o.pos).len() > p.body.reach() + o.radius {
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
            let thrown = o.vel.len() > CRUSH_SPEED * 0.8 && o.last_mover != peer;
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
            let slammed = contact.closing > SLAM_SPEED && before.len() < contact.closing;
            if let (true, Some(bully)) = (slammed, self.knocker(idx)) {
                self.obstacles[i].crush_cooldown = CRUSH_RELOAD;
                let damage = slam_damage(contact.closing);
                self.slam(bully, idx, damage, at);
                self.events.push(SimEvent::at(EVENT_CRUSH, at, self.players[idx].y, damage, contact.normal.angle()));
            }
        }
    }

    fn press_rim(&mut self) {
        for idx in 0..self.players.len() {
            let p = &self.players[idx];
            let Some(at) = p.body.nodes.iter().map(|n| n.pos).max_by(|a, b| a.len_sq().total_cmp(&b.len_sq())) else { continue };
            let out = at.normalized();
            let closing = p.vel.dot(out);
            if !p.alive || at.len() < self.arena_radius - RIM_TOUCH || closing < SLAM_SPEED {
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

    fn press_drifters(&mut self, i: usize) {
        let o = self.obstacles[i];
        let expel = |pos: &mut Vec2, vel: &mut Vec2, y: f32, radius: f32| {
            let gap = *pos - o.pos;
            let limit = o.radius + radius;
            if (y - o.y).abs() > LAYER_REACH || gap.len_sq() > limit * limit {
                return;
            }
            let normal = gap.normalized();
            *pos = o.pos + normal * limit;
            *vel += normal * (o.vel - *vel).dot(normal).max(0.0);
        };
        for m in self.primitives.iter_mut().filter(|m| m.active && m.captor == 0) {
            expel(&mut m.pos, &mut m.vel, m.y, m.radius * 0.8);
        }
        for k in self.pickups.iter_mut().filter(|k| k.captor == 0) {
            expel(&mut k.pos, &mut k.vel, k.y, 0.2);
        }
        for b in &mut self.bombs {
            expel(&mut b.pos, &mut b.vel, b.y, 0.1);
        }
    }

    pub(crate) fn hide_cells(&mut self) {
        for p in &mut self.players {
            let inside = self.obstacles.iter().any(|o| !o.solid() && (o.y - p.y).abs() < LAYER_REACH && (o.pos - p.pos).len() < o.radius - 0.4);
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
        let y = DepthLayer::Pelagic.y_height();
        let wall = if rim { sim.arena_radius } else { 13.0 };
        for (peer, at) in [(1, EAST * (wall - 3.0)), (2, Vec2::new(0.0, 20.0))] {
            sim.add_player(peer, false, peer as u8);
            let p = sim.players.last_mut().unwrap();
            (p.pos, p.heading, p.depth, p.y, p.grace) = (at, 0.0, DepthLayer::Pelagic, y, 0.0);
            p.organs.clear();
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
            let front = p.body.nodes.iter().map(|n| n.pos.x).fold(f32::MIN, f32::max);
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

    fn shatter(mode: GameMode, at: Vec2) -> WorldSim {
        let mut sim = WorldSim::new(7, GameMode::Duel);
        sim.mode = mode;
        let shell = sim.obstacles.iter().position(|o| o.kind == ObstacleKind::Frustule && o.pos == at).unwrap();
        sim.chip(shell, 1000.0, at + EAST);
        sim.step_obstacles(DT);
        sim
    }

    fn coils(sim: &WorldSim) -> Vec<&Pickup> {
        sim.pickups.iter().filter(|k| k.kind == PickupKind::TornOrgan).collect()
    }

    #[test]
    fn one_duel_shell_bursts_into_acid_and_the_other_drops_a_live_coil() {
        let (acid_at, spark_at) = (Vec2::new(10.0, -7.5), Vec2::new(-10.0, 7.5));

        let acid = shatter(GameMode::Duel, acid_at);
        assert!(acid.bombs.len() == CORE_PUFFS && coils(&acid).is_empty());
        for b in &acid.bombs {
            assert!(b.owner_peer == 0 && b.vel.dot(b.pos - acid_at) > 0.0, "{b:?}");
        }
        let drift = acid.bombs.iter().fold(Vec2::ZERO, |sum, b| sum + b.vel);
        assert!(drift.len() < 1e-3, "the burst leans to {drift:?}");

        let mut spark = shatter(GameMode::Duel, spark_at);
        assert!(spark.bombs.is_empty());
        let [coil] = coils(&spark)[..] else { panic!("one coil must drop") };
        assert_eq!((coil.organ_kind, coil.pos, coil.captor), (OrganKind::Shock, spark_at, 0));
        spark.bombs = acid.bombs.iter().cloned().map(|b| SporeBomb { pos: b.pos - acid_at + spark_at, ..b }).collect();
        spark.events.clear();
        (0..60).for_each(|_| spark.step(DT));
        assert!(coils(&spark).is_empty() && spark.bombs.is_empty(), "the coil must cook off and burn the cloud");
        assert!(spark.events.iter().any(|e| e.kind == EVENT_STORM && e.param_a == CORE_PUFFS as f32));

        for at in [acid_at, spark_at] {
            let plain = shatter(GameMode::Ffa, at);
            assert!(plain.bombs.is_empty() && coils(&plain).is_empty() && plain.pickups.len() == 5);
        }
    }

    #[test]
    fn duel_acid_burns_both_cells_alike_and_eats_armor() {
        let mut sim = WorldSim::new(7, GameMode::Duel);
        (1..=2).for_each(|peer| sim.add_player(peer, false, peer as u8));
        sim.obstacles.clear();
        let shell = Obstacle::new(ObstacleKind::Frustule, EAST * 3.0, DepthLayer::Pelagic.y_height(), 1.6, 0.3);
        sim.spill_core(&shell);
        for p in &mut sim.players {
            (p.pos, p.heading, p.grace) = (shell.pos - EAST.perp() * 2.5, EAST.perp().angle() - 1.5, 0.0);
            p.attach_or_upgrade_organ(OrganKind::Armor, 1.5);
            p.regrow_body();
        }
        let plates = |sim: &WorldSim| -> Vec<f32> { sim.players.iter().flat_map(|p| &p.organs).filter(|o| o.kind == OrganKind::Armor).map(|o| o.hp).collect() };
        let (hp, armor): (Vec<f32>, _) = (sim.players.iter().map(|p| p.hp).collect(), plates(&sim));
        (0..60).for_each(|_| sim.step_bombs(DT));
        let lost: Vec<f32> = sim.players.iter().zip(&hp).map(|(p, hp)| hp - p.hp).collect();
        assert!(lost[0] > 1.0 && (lost[0] - lost[1]).abs() < 0.05 * lost[0], "acid took {lost:?}");
        let left = plates(&sim);
        assert!(armor.len() == 2 && left.iter().zip(&armor).all(|(now, was)| now < was), "plates {armor:?} -> {left:?}");
    }
}
