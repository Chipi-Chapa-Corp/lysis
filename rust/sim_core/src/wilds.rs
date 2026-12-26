use crate::combat::{Harm, WaveKind};
use crate::terrain::ObstacleKind;
use crate::types::*;
use crate::world::*;
use core::f32::consts::{FRAC_PI_2, PI, TAU};

pub const FIRST_BOSS: f32 = 75.0;
pub const FIRST_HAPPENING: f32 = 40.0;
const BOSS_EVERY: f32 = 105.0;
const BOSS_TOUGHNESS: f32 = 1.9;
const BROOD_TOUGHNESS: f32 = 0.8;
const TIDE_PUFFS: usize = 54;
const RIP_SPEED: f32 = 15.0;
const RIP_HALF_WIDTH: f32 = 7.0;
const GEYSER_EVERY: f32 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BossKind {
    Matriarch,
    Dynamo,
    Maw,
    Daughter,
}

impl BossKind {
    pub const ALL: [Self; 4] = [Self::Matriarch, Self::Dynamo, Self::Maw, Self::Daughter];

    pub fn toughness(self) -> f32 {
        if self == Self::Daughter { BROOD_TOUGHNESS } else { BOSS_TOUGHNESS }
    }

    fn mass(self) -> f32 {
        match self {
            Self::Matriarch => 15.0,
            Self::Dynamo => 9.0,
            Self::Maw => 13.0,
            Self::Daughter => 4.0,
        }
    }

    fn organs(self) -> Vec<OrganSlot> {
        use OrganKind::*;
        let set: &[(OrganKind, u8, f32)] = match self {
            Self::Matriarch => &[
                (Spike, 2, 0.0), (Spike, 2, 0.75), (Spike, 2, -0.75), (Spike, 2, 1.55), (Spike, 2, -1.55), (Needler, 2, 2.3), (Needler, 2, -2.3),
                (Flagellum, 3, PI - 0.3), (Flagellum, 3, PI + 0.3),
            ],
            Self::Dynamo => &[
                (Armor, 2, FRAC_PI_2), (Armor, 2, -FRAC_PI_2), (Armor, 2, PI), (Shock, 2, 1.0), (Shock, 2, -1.0), (Shock, 1, 2.4),
                (Spike, 2, 0.0), (Jet, 2, 2.7), (Flagellum, 2, -2.7),
            ],
            Self::Maw => &[
                (Mandible, 4, 0.0), (Vacuole, 4, 1.3), (Vacuole, 1, -1.3), (Toxin, 2, 2.4), (Toxin, 2, -2.4), (Flagellum, 2, PI),
                (Ocellus, 2, 0.75), (Ocellus, 2, -0.75),
            ],
            Self::Daughter => &[(Spike, 1, 0.0), (Spike, 1, 1.3), (Spike, 1, -1.3), (Flagellum, 2, PI)],
        };
        set.iter().map(|&(kind, level, at)| OrganSlot::new(kind, level, at)).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HappeningKind {
    MarineSnow,
    PhageBloom,
    Riptide,
    RedTide,
    Upheaval,
}

impl HappeningKind {
    pub const ALL: [Self; 5] = [Self::MarineSnow, Self::PhageBloom, Self::Riptide, Self::RedTide, Self::Upheaval];

    fn seconds(self) -> f32 {
        match self {
            Self::Riptide => 11.0,
            Self::Upheaval => 9.0,
            _ => 6.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Happening {
    pub kind: HappeningKind,
    pub at: Vec2,
    pub y: f32,
    pub angle: f32,
    pub left: f32,
    pub vent: Vec2,
}

impl WorldSim {
    pub fn summon(&mut self, kind: BossKind, at: Vec2, depth: DepthLayer) -> i32 {
        self.boss_serial += 1;
        let peer = -900 - self.boss_serial;
        let mut cell = PlayerCell::new(peer, true, 200, at, depth);
        cell.boss = Some(kind);
        cell.organs = kind.organs();
        cell.mass = kind.mass();
        cell.heading = (-at).angle();
        cell.recompute_derived();
        cell.hp = cell.max_hp;
        cell.regrow_body();
        self.obstacles.retain(|o| (o.y - cell.y).abs() > 4.0 || (o.pos - at).len() > o.radius + cell.radius() + 1.0);
        self.players.push(cell);
        self.events.push(SimEvent::at(EVENT_BOSS, at, depth.y_height(), kind as u8 as f32, peer as f32));
        peer
    }

    pub(crate) fn boss_falls(&mut self, idx: usize, kind: BossKind) {
        let p = &self.players[idx];
        let (pos, y, depth, heading) = (p.pos, p.y, p.depth, p.heading);
        let slayer = self.players.iter().position(|q| q.peer_id == p.last_attacker_peer && q.boss.is_none());
        if kind == BossKind::Matriarch {
            for side in [FRAC_PI_2, -FRAC_PI_2] {
                self.summon(BossKind::Daughter, pos + Vec2::from_angle(heading + side) * 2.6, depth);
            }
            return;
        }
        let bounty = if kind == BossKind::Daughter { 6 } else { 14 };
        for k in 0..bounty {
            let out = Vec2::from_angle(k as f32 * TAU / bounty as f32);
            self.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, pos + out * 1.5, y, out * 7.0, 14.0);
        }
        if let (Some(slayer), true) = (slayer, kind != BossKind::Daughter) {
            self.offer(slayer);
        }
    }

    pub(crate) fn step_wilds(&mut self, dt: f32) {
        self.boss_timer -= dt;
        if self.boss_timer <= 0.0 {
            self.boss_timer = BOSS_EVERY;
            if self.players.iter().all(|p| p.boss.is_none()) {
                let kind = BossKind::ALL[self.rng.usize(3)];
                let at = Vec2::from_angle(self.rng.range(0.0, TAU)) * (self.arena_radius * 0.72);
                self.summon(kind, at, DepthLayer::Pelagic);
            }
        }
        self.happening_timer -= dt;
        if self.happening_timer <= 0.0 {
            self.happening_timer = self.rng.range(34.0, 50.0);
            let kind = HappeningKind::ALL[self.rng.usize(HappeningKind::ALL.len())];
            self.unleash(kind);
        }
        if let Some(mut now) = self.happening {
            now.left -= dt;
            self.carry_on(&mut now, dt);
            self.happening = (now.left > 0.0).then_some(now);
        }
    }

    pub fn unleash(&mut self, kind: HappeningKind) {
        let crowd: Vec<(Vec2, f32)> = self.players.iter().filter(|p| p.alive && p.boss.is_none()).map(|p| (p.pos, p.y)).collect();
        if crowd.is_empty() {
            return;
        }
        let (near, y) = crowd[self.rng.usize(crowd.len())];
        let angle = self.rng.range(0.0, TAU);
        let at = (near + Vec2::from_angle(angle) * 11.0).clamp_len(self.arena_radius - 8.0);
        let layer = DepthLayer::ALL.into_iter().min_by(|a, b| (a.y_height() - y).abs().total_cmp(&(b.y_height() - y).abs())).unwrap();
        let y = layer.y_height();
        match kind {
            HappeningKind::MarineSnow => {
                for k in 0..16 {
                    let out = Vec2::from_angle(k as f32 * 2.4) * (1.0 + k as f32 * 0.32);
                    self.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, at + out, y + 5.0, Vec2::ZERO, 11.0);
                }
                self.place_obstacle(ObstacleKind::Frustule, y);
            }
            HappeningKind::PhageBloom => {
                let empty: Vec<usize> = (0..self.primitives.len()).filter(|&i| !self.primitives[i].active).take(13).collect();
                for (k, i) in empty.into_iter().enumerate() {
                    self.primitives[i] = Primitive::spawn(PrimitiveSpecies::Parasite, at + Vec2::from_angle(k as f32) * 2.0, layer, 0.44);
                }
            }
            HappeningKind::RedTide => {
                for k in 0..TIDE_PUFFS {
                    let out = Vec2::from_angle(k as f32 * 2.4) * (1.5 * (k as f32).sqrt());
                    self.bombs.push(SporeBomb {
                        active: true,
                        owner_peer: 0,
                        pos: at + out,
                        y,
                        vel: Vec2::ZERO,
                        radius: 1.0,
                        max_radius: 3.2,
                        damage: 3.6,
                        ttl: 13.0,
                        max_ttl: 13.0,
                    });
                }
            }
            HappeningKind::Upheaval => self.events.push(SimEvent::at(EVENT_RUMBLE, at, y, 1.0, 0.0)),
            HappeningKind::Riptide => {}
        }
        self.happening = Some(Happening { kind, at, y, angle, left: kind.seconds(), vent: at });
        self.events.push(SimEvent::at(EVENT_HAPPENING, at, y, kind as u8 as f32, angle));
    }

    fn carry_on(&mut self, now: &mut Happening, dt: f32) {
        match now.kind {
            HappeningKind::Riptide => {
                let along = Vec2::from_angle(now.angle + FRAC_PI_2);
                let depth_in = |at: Vec2| (1.0 - ((at - now.at).dot(along.perp()) / RIP_HALF_WIDTH).abs()).clamp(0.0, 0.5) * 2.0;
                for k in 0..90 {
                    let at = now.at + along * ((k / 5) as f32 * 6.0 - 54.0) + along.perp() * ((k % 5) as f32 - 2.0) * 2.4;
                    let lag = (RIP_SPEED - self.fluid.sample(at).dot(along)).max(0.0);
                    self.fluid.push(at, along * (lag * 1.2));
                }
                for p in self.players.iter_mut().filter(|p| p.alive) {
                    p.shove(along * (p.body.mass * 8.0 * depth_in(p.pos) * dt));
                }
                for o in self.obstacles.iter_mut().filter(|o| o.kind == ObstacleKind::Frustule) {
                    o.vel += along * (9.0 * depth_in(o.pos) * dt);
                }
            }
            HappeningKind::Upheaval if (now.left / GEYSER_EVERY) as u32 != ((now.left + dt) / GEYSER_EVERY) as u32 => {
                self.shockwave(None, now.vent, now.y, 4.5, 7.0, 9.0, Harm::Blast);
                self.wave(WaveKind::Blast, now.vent, now.y, 4.5);
                self.events.push(SimEvent::at(EVENT_ERUPT, now.vent, now.y, 0.8, 0.0));
                now.vent = now.at + Vec2::from_angle(self.rng.range(0.0, TAU)) * self.rng.range(0.0, 9.0);
                if now.left > GEYSER_EVERY {
                    self.events.push(SimEvent::at(EVENT_RUMBLE, now.vent, now.y, 1.0, 0.0));
                }
            }
            _ => {}
        }
    }
}
