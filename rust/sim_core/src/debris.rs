use crate::body::SoftBody;
use crate::fluid::FluidGrid;
use crate::types::{Rng, Vec2};

pub const DEBRIS_STRIDE: usize = 20;
const CAPACITY: usize = 1000;
const ICHOR_SPREADING: f32 = 0.24;
const ICHOR_LENGTH: f32 = 1.7;
const ICHOR_INV_SQRT_LEN: f32 = 0.7669649888473704;
const ICHOR_OPACITY: f32 = 1.4;
const FADE_OUT: f32 = 0.25;
const INV_FADE_OUT: f32 = 1.0 / FADE_OUT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DebrisKind {
    Goo = 0,
    Bubble = 1,
    Shard = 2,
    Ichor = 3,
}

impl DebrisKind {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Goo,
            1 => Self::Bubble,
            2 => Self::Shard,
            _ => Self::Ichor,
        }
    }

    const fn buoyancy(self) -> f32 {
        match self {
            Self::Goo => -0.25,
            Self::Bubble => 7.5,
            Self::Shard => -3.2,
            Self::Ichor => -0.05,
        }
    }

    const fn drag(self) -> f32 {
        match self {
            Self::Goo => 0.42,
            Self::Bubble => 0.55,
            Self::Shard => 0.24,
            Self::Ichor => 0.70,
        }
    }

    const fn lifetime(self) -> f32 {
        match self {
            Self::Goo => 0.60,
            Self::Bubble => 0.55,
            Self::Shard => 0.80,
            Self::Ichor => 0.65,
        }
    }

    const fn inv_lifetime(self) -> f32 {
        match self {
            Self::Goo => 1.0 / 0.60,
            Self::Bubble => 1.0 / 0.55,
            Self::Shard => 1.0 / 0.80,
            Self::Ichor => 1.0 / 0.65,
        }
    }
}

struct Piece {
    kind: DebrisKind,
    pos: Vec2,
    y: f32,
    vel: Vec2,
    rise: f32,
    radius: f32,
    age: f32,
    angle: f32,
    spin: f32,
    seed: f32,
    color: [f32; 3],
}

pub struct Burst {
    pub kind: DebrisKind,
    pub count: usize,
    pub at: Vec2,
    pub y: f32,
    pub vel: Vec2,
    pub spread: f32,
    pub radius: f32,
    pub color: [f32; 3],
}

pub struct DebrisField {
    pieces: Vec<Piece>,
    rng: Rng,
}

impl Default for DebrisField {
    fn default() -> Self {
        Self { pieces: Vec::new(), rng: Rng::new(0x0DEB_A15E) }
    }
}

impl DebrisField {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    pub fn burst(&mut self, b: Burst) {
        let overflow = (self.pieces.len() + b.count).saturating_sub(CAPACITY);
        self.pieces.drain(..overflow.min(self.pieces.len()));
        for _ in 0..b.count {
            let r = &mut self.rng;
            let scatter = Vec2::from_angle(r.range(0.0, core::f32::consts::TAU)) * (b.spread * r.next_f32().sqrt());
            let vel = b.vel * r.range(0.4, 1.1) + scatter;
            let (size, angle) = match b.kind {
                DebrisKind::Ichor => (1.0, vel.angle()),
                _ => (0.3 + 0.9 * r.next_f32().powi(2), r.range(0.0, core::f32::consts::TAU)),
            };
            self.pieces.push(Piece {
                kind: b.kind,
                pos: b.at + scatter * 0.03,
                y: b.y + r.range(-0.15, 0.25),
                vel,
                rise: r.range(-0.4, 0.6) * b.spread,
                radius: b.radius * size,
                age: 0.0,
                angle,
                spin: r.range(-7.0, 7.0),
                seed: r.next_f32(),
                color: b.color,
            });
        }
    }

    pub fn collide<'a>(&mut self, bodies: impl Iterator<Item = (f32, &'a SoftBody)>) {
        if self.pieces.is_empty() {
            return;
        }
        for (y, body) in bodies {
            let reach = body.reach();
            let reach_sq = reach * reach;
            let y_band = body.scale * 0.45;
            let com = body.com;
            for p in &mut self.pieces {
                if (p.y - y).abs() > y_band || (p.pos - com).len_sq() > reach_sq || !body.contains(p.pos) {
                    continue;
                }
                let surface = body.nearest_surface(p.pos);
                p.pos = surface.point + surface.normal * (p.radius * 0.5 + body.padding(&surface));
                let closing = (body.point_velocity(surface.point) - p.vel).dot(surface.normal).max(0.0);
                p.vel += surface.normal * (closing * 1.3);
            }
        }
    }

    pub fn step(&mut self, fluid: &FluidGrid, dt: f32) {
        if self.pieces.is_empty() {
            return;
        }
        let calm = fluid.calm_water;
        for p in &mut self.pieces {
            let follow = 1.0 - (-p.kind.drag() * dt / p.radius).exp();
            let flow = if calm { Vec2::ZERO } else { fluid.sample(p.pos) };
            p.vel += (flow - p.vel) * follow;
            p.rise += p.kind.buoyancy() * dt;
            p.rise -= p.rise * follow;
            p.spin -= p.spin * follow * 0.4;
            p.pos += p.vel * dt;
            p.y += p.rise * dt;
            p.angle += p.spin * dt;
            p.age += dt;
        }
        self.pieces.retain(|p| p.age < p.kind.lifetime());
    }

    pub fn write_instances(&self, ichor: bool, out: &mut Vec<f32>) {
        out.clear();
        if self.pieces.is_empty() {
            return;
        }
        out.reserve(self.pieces.len() * DEBRIS_STRIDE);
        for p in self.pieces.iter().filter(|p| (p.kind == DebrisKind::Ichor) == ichor) {
            let remaining = p.kind.lifetime() - p.age;
            let life = remaining * p.kind.inv_lifetime();
            let (size, strength, long, wide, heading) = match p.kind {
                DebrisKind::Ichor => {
                    let s = (p.radius * p.radius + (ICHOR_SPREADING * ICHOR_SPREADING) * p.age).sqrt();
                    (s, ICHOR_OPACITY * life * (1.0 - life), s * ICHOR_LENGTH, s * ICHOR_INV_SQRT_LEN, p.angle)
                }
                DebrisKind::Goo => {
                    let s = p.radius * (remaining * INV_FADE_OUT).min(1.0) * (p.age * 22.0).min(1.0);
                    let speed_sq = p.vel.len_sq();
                    if speed_sq > 0.01 {
                        let speed = speed_sq.sqrt();
                        let stretch = 1.0 + (speed * 0.09).min(1.4);
                        (s, life, s * stretch, s / stretch.sqrt(), p.vel.angle())
                    } else {
                        let stretch = 1.0 + (speed_sq.sqrt() * 0.09).min(1.4);
                        (s, life, s * stretch, s / stretch.sqrt(), p.angle)
                    }
                }
                DebrisKind::Bubble | DebrisKind::Shard => {
                    let s = p.radius * (remaining * INV_FADE_OUT).min(1.0) * (p.age * 22.0).min(1.0);
                    (s, life, s, s, p.angle)
                }
            };
            let (s, c) = heading.sin_cos();
            out.extend_from_slice(&[
                c * long, 0.0, -s * wide, p.pos.x,
                0.0, wide, 0.0, p.y,
                s * long, 0.0, c * wide, p.pos.y,
                p.color[0], p.color[1], p.color[2], strength,
                p.kind as u8 as f32, p.seed, p.angle, size,
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_rise_shards_sink_and_all_of_them_follow_the_current() {
        let mut fluid = FluidGrid::new(72.0);
        let mut field = DebrisField::default();
        for kind in [DebrisKind::Bubble, DebrisKind::Shard] {
            field.burst(Burst { kind, count: 40, at: Vec2::ZERO, y: 0.0, vel: Vec2::ZERO, spread: 0.0, radius: 0.1, color: [1.0; 3] });
        }
        for _ in 0..30 {
            for gx in -4..=4 {
                for gy in -4..=4 {
                    fluid.push(Vec2::new(gx as f32 * 0.7, gy as f32 * 0.7), Vec2::new(0.2, 0.0));
                }
            }
            field.step(&fluid, 1.0 / 60.0);
        }
        let mean = |kind: DebrisKind, f: fn(&Piece) -> f32| {
            let of_kind: Vec<f32> = field.pieces.iter().filter(|p| p.kind == kind).map(f).collect();
            of_kind.iter().sum::<f32>() / of_kind.len() as f32
        };
        assert!(mean(DebrisKind::Bubble, |p| p.y) > 0.25);
        assert!(mean(DebrisKind::Shard, |p| p.y) < -0.1);
        assert!(mean(DebrisKind::Bubble, |p| p.pos.x) > 0.5 && mean(DebrisKind::Shard, |p| p.pos.x) > 0.5);
    }

    #[test]
    fn ichor_rides_the_current_and_spreads_as_it_thins() {
        let mut fluid = FluidGrid::new(72.0);
        let mut field = DebrisField::default();
        field.burst(Burst { kind: DebrisKind::Ichor, count: 1, at: Vec2::ZERO, y: 0.0, vel: Vec2::ZERO, spread: 0.0, radius: 0.1, color: [1.0; 3] });
        let width = |field: &DebrisField| {
            let mut out = Vec::new();
            field.write_instances(true, &mut out);
            out[19]
        };
        let fresh = width(&field);
        for _ in 0..30 {
            let at = field.pieces[0].pos;
            fluid.push(at, Vec2::new(0.6, 0.0));
            field.step(&fluid, 1.0 / 60.0);
        }
        let (drift, water) = (field.pieces[0].vel, fluid.sample(field.pieces[0].pos));
        assert!(water.x > 0.5 && (drift - water).len() < water.len() * 0.35, "ichor {drift:?} must move with the water {water:?}");
        assert!(width(&field) > fresh * 1.4);
    }
}
