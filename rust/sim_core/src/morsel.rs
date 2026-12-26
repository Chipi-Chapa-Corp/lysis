use crate::body::{self, SoftBody};
use crate::types::Vec2;
use crate::world::wrap_angle;

const MOUTH_ARC: f32 = 0.85;
const STAB_SPEED: f32 = 1.6;
const FLANK_RESTITUTION: f32 = 0.35;
const TAIL_THICKNESS: f32 = 0.08;
const SUCTION: f32 = 16.0;
const SUCTION_RANGE: f32 = 1.9;

#[derive(Clone, Copy, Debug)]
pub struct Morsel {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub mass: f32,
    pub slips_past_blades: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meeting {
    Apart,
    Shoved { mount: f32 },
    Stabbed { slot: usize, speed: f32 },
    Mouthed,
}

impl SoftBody {
    pub fn meet(&mut self, m: &mut Morsel, mouths: &[f32]) -> Meeting {
        let mut meeting = Meeting::Apart;
        self.lash(m);
        let range = self.reach() + m.radius;
        if (m.pos - self.com).len_sq() > range * range {
            return meeting;
        }
        for rod in self.rods.clone() {
            if rod.sharp && m.slips_past_blades {
                continue;
            }
            let (root, tip) = body::span(self, &rod);
            let axis = tip - root;
            let at = root + axis * ((m.pos - root).dot(axis) / axis.len_sq()).clamp(0.0, 1.0);
            let gap = m.pos - at;
            let limit = rod.radius * self.scale + m.radius;
            if gap.len() >= limit {
                continue;
            }
            let normal = if gap.len() > 1e-4 { gap.normalized() } else { axis.normalized() };
            let speed = self.bounce(m, at, normal);
            m.pos = at + normal * limit;
            if rod.sharp && speed > STAB_SPEED {
                meeting = Meeting::Stabbed { slot: rod.slot, speed };
            }
        }

        let surface = self.nearest_surface(m.pos);
        let inside = self.contains(m.pos);
        let side = if inside { -1.0 } else { 1.0 };
        let gap = m.radius + self.padding(&surface) - side * surface.distance;
        if gap <= 0.0 {
            return meeting;
        }
        let mount = surface.mount();
        if mouths.iter().any(|&mouth| wrap_angle(mount - mouth).abs() < MOUTH_ARC) {
            return Meeting::Mouthed;
        }
        let normal = if inside || surface.distance < 1e-4 { surface.normal } else { (m.pos - surface.point).normalized() };
        self.bounce(m, surface.point, normal);
        m.pos += normal * gap;
        if meeting == Meeting::Apart { Meeting::Shoved { mount } } else { meeting }
    }

    pub fn inhale(&self, m: &mut Morsel, mouths: &[f32], dt: f32) {
        for &mouth in mouths {
            let to_mouth = self.mount_point(mouth) - m.pos;
            let distance = to_mouth.len();
            let range = SUCTION_RANGE * self.scale;
            if distance < range && distance > 1e-3 && to_mouth.dot(self.mount_dir(mouth)) < 0.0 {
                m.vel += to_mouth * (SUCTION * (1.0 - distance / range) * dt / distance);
            }
        }
    }

    fn bounce(&mut self, m: &mut Morsel, at: Vec2, normal: Vec2) -> f32 {
        let closing = (self.point_velocity(at) - m.vel).dot(normal);
        if closing > 0.0 {
            let impulse = normal * (closing * (1.0 + FLANK_RESTITUTION) / (self.inverse_mass_at(at, normal) + 1.0 / m.mass));
            m.vel += impulse * (1.0 / m.mass);
            self.apply_impulse(at, -impulse);
        }
        closing
    }

    fn lash(&mut self, m: &mut Morsel) {
        let limit = TAIL_THICKNESS * self.scale + m.radius;
        for n in self.tails.iter_mut().flat_map(|t| &mut t.points[1..]) {
            let gap = m.pos - n.pos;
            let distance = gap.len();
            if distance >= limit || distance < 1e-4 {
                continue;
            }
            let normal = gap * (1.0 / distance);
            let closing = (n.vel - m.vel).dot(normal).max(0.0);
            let impulse = normal * (closing / (1.0 / n.mass + 1.0 / m.mass));
            m.vel += impulse * (1.0 / m.mass);
            n.vel += impulse * (-1.0 / n.mass);
            m.pos += normal * (limit - distance);
        }
    }
}

pub fn jostle(morsels: &mut [&mut Morsel], heights: &[f32]) {
    for i in 1..morsels.len() {
        let (left, right) = morsels.split_at_mut(i);
        let b = &mut *right[0];
        for (a, y) in left.iter_mut().zip(heights) {
            let gap = b.pos - a.pos;
            let limit = a.radius + b.radius;
            if (y - heights[i]).abs() > limit || gap.len_sq() >= limit * limit || gap.len_sq() < 1e-8 {
                continue;
            }
            let distance = gap.len();
            let normal = gap * (1.0 / distance);
            let total = a.mass + b.mass;
            let closing = (a.vel - b.vel).dot(normal).max(0.0);
            let impulse = closing * (1.0 + FLANK_RESTITUTION) * a.mass * b.mass / total;
            a.vel += normal * (-impulse / a.mass);
            b.vel += normal * (impulse / b.mass);
            a.pos += normal * (-(limit - distance) * b.mass / total);
            b.pos += normal * ((limit - distance) * a.mass / total);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Rng;

    #[test]
    fn random_morsels_never_stay_inside_a_body_and_momentum_is_conserved() {
        let mut rng = Rng::new(4);
        for case in 0..400 {
            let mut body = SoftBody::new(Vec2::ZERO, rng.range(-3.0, 3.0), 1.29, 1.15, &[]);
            let heading = body.angle;
            body.align(Vec2::ZERO, Vec2::new(rng.range(-9.0, 9.0), rng.range(-9.0, 9.0)), heading, rng.range(-3.0, 3.0));
            let mut m = Morsel {
                pos: Vec2::new(rng.range(-1.8, 1.8), rng.range(-1.8, 1.8)),
                vel: Vec2::new(rng.range(-6.0, 6.0), rng.range(-6.0, 6.0)),
                radius: rng.range(0.2, 0.8),
                mass: rng.range(0.05, 0.4),
                slips_past_blades: false,
            };
            let before = body.vel * body.mass + m.vel * m.mass;
            body.meet(&mut m, &[]);
            let after = body.vel * body.mass + m.vel * m.mass;
            assert!((after - before).len() < 1e-3, "case {case}: {before:?} -> {after:?}");
            assert!(!body.contains(m.pos), "case {case}: still inside");
            assert!(body.nearest_surface(m.pos).distance > m.radius * 0.7, "case {case}: still overlapping");
        }
    }
}
