use crate::fluid::FluidGrid;
use crate::types::{Rng, Vec2};

struct Mote {
    pos: Vec2,
    y: f32,
    vel: Vec2,
    size: f32,
    seed: f32,
}

pub struct MoteField {
    motes: Vec<Mote>,
    half: Vec2,
}

pub const MOTE_STRIDE: usize = 16;
const RESPONSE: f32 = 7.0;

impl MoteField {
    pub fn new(count: usize, half: Vec2) -> Self {
        let mut rng = Rng::new(0x51ED_2701);
        let motes = (0..count)
            .map(|_| Mote {
                pos: Vec2::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y)),
                y: rng.range(-9.0, 7.0),
                vel: Vec2::ZERO,
                size: 0.012 + 0.034 * rng.next_f32().powi(3),
                seed: rng.next_f32(),
            })
            .collect();
        Self { motes, half }
    }

    pub fn step(&mut self, fluid: &FluidGrid, focus: Vec2, dt: f32) {
        let follow = 1.0 - (-RESPONSE * dt).exp();
        for m in &mut self.motes {
            m.vel += (fluid.sample(m.pos) - m.vel) * follow;
            m.pos += m.vel * dt;
            m.pos.x = wrap_around(m.pos.x, focus.x, self.half.x);
            m.pos.y = wrap_around(m.pos.y, focus.y, self.half.y);
        }
    }

    pub fn write_instances(&self, out: &mut Vec<f32>) {
        out.clear();
        for m in &self.motes {
            let speed = m.vel.len();
            let dir = if speed > 0.05 { m.vel * (1.0 / speed) } else { Vec2::from_angle(m.seed * 6.28) };
            let length = m.size * (1.0 + speed * 0.42);
            out.extend_from_slice(&[
                dir.x * length, 0.0, -dir.y * m.size, m.pos.x,
                0.0, m.size, 0.0, m.y,
                dir.y * length, 0.0, dir.x * m.size, m.pos.y,
                m.seed, speed, 0.0, 0.0,
            ]);
        }
    }
}

fn wrap_around(x: f32, center: f32, half: f32) -> f32 {
    center + (x - center + half).rem_euclid(half * 2.0) - half
}
