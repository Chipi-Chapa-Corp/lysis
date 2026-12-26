use crate::types::{PickupKind, PrimitiveSpecies, Vec2};
use crate::terrain::ObstacleKind;
use crate::world::{Pickup, WorldSim};

const HOLE_SPAN: f32 = 4.4;
const LIPID: f32 = 5.0;
const FLESH: f32 = 6.0;

pub const MEAL_STRIDE: usize = 5;
pub const GENE_STRIDE: usize = 6;

struct Instance {
    pos: Vec2,
    y: f32,
    heading: f32,
    size: f32,
    species: f32,
    phase: f32,
    digest: f32,
    speed: f32,
}

impl Instance {
    #[inline]
    fn write(&self, out: &mut Vec<f32>) {
        let (s, c) = self.heading.sin_cos();
        let k = self.size;
        out.extend_from_slice(&[
            c * k, 0.0, -s * k, self.pos.x,
            0.0, k, 0.0, self.y,
            s * k, 0.0, c * k, self.pos.y,
            1.0, 1.0, 1.0, 1.0,
            self.species, self.phase, self.digest, self.speed,
        ]);
    }
}

impl Pickup {
    fn look(&self) -> f32 {
        match self.kind {
            PickupKind::Heal => PrimitiveSpecies::Photocyte as u8 as f32,
            PickupKind::Flesh => FLESH,
            PickupKind::Biomass | PickupKind::TornOrgan => LIPID,
        }
    }
}

pub fn write_plankton(world: &WorldSim, ahead: f32, out: &mut Vec<f32>) {
    out.clear();
    if !world.primitives.is_empty() {
        out.reserve((world.primitives.len() + world.pickups.len()) * 20);
        for m in world.primitives.iter() {
            if !m.active {
                continue;
            }
            Instance {
                pos: m.pos + m.vel * ahead,
                y: m.y,
                heading: m.heading + m.spin * ahead,
                size: m.radius,
                species: m.species as u8 as f32,
                phase: m.phase,
                digest: m.digest,
                speed: m.vel.len(),
            }
            .write(out);
        }
    }
    if !world.pickups.is_empty() {
        let t_head = world.time * 0.5;
        let t_phase = world.time * 2.0;
        for (i, k) in world.pickups.iter().enumerate() {
            if !k.active || k.kind == PickupKind::TornOrgan {
                continue;
            }
            Instance {
                pos: k.pos + k.vel * ahead,
                y: k.y,
                heading: t_head + i as f32,
                size: k.size(),
                species: k.look(),
                phase: t_phase + i as f32 * 1.7,
                digest: k.digest,
                speed: k.vel.len(),
            }
            .write(out);
        }
    }
}

const NEEDLE: f32 = 7.0;
const CANOPY: f32 = 1.3;

pub fn write_darts(world: &WorldSim, ahead: f32, out: &mut Vec<f32>) {
    for d in &world.darts {
        Instance {
            pos: d.pos + d.vel * ahead,
            y: d.y,
            heading: d.vel.angle(),
            size: 0.55,
            species: NEEDLE,
            phase: if d.charged { 1.0 } else { 0.0 },
            digest: 0.0,
            speed: d.vel.len(),
        }
        .write(out);
    }
}

pub fn write_obstacles(world: &WorldSim, mats: bool, ahead: f32, out: &mut Vec<f32>) {
    out.clear();
    for o in world.obstacles.iter().filter(|o| (o.kind == ObstacleKind::Mat) == mats) {
        Instance {
            pos: o.pos + o.vel * ahead,
            y: if mats { o.y + CANOPY } else { o.y },
            heading: o.angle + o.spin * ahead,
            size: o.radius,
            species: o.kind as u8 as f32,
            phase: o.seed,
            digest: 1.0 - o.integrity(),
            speed: 0.0,
        }
        .write(out);
    }
}

pub fn write_waves(world: &WorldSim, out: &mut Vec<f32>) {
    out.clear();
    for w in &world.waves {
        Instance { pos: w.pos, y: w.y, heading: 0.0, size: w.reach, species: w.kind as u8 as f32, phase: w.age, digest: 0.0, speed: 0.0 }.write(out);
    }
}

pub fn write_holes(world: &WorldSim, out: &mut Vec<f32>) {
    out.clear();
    for p in world.players.iter().filter(|p| p.alive && p.inhale > 0.0) {
        Instance { pos: p.hole(), y: p.y, heading: 0.0, size: HOLE_SPAN, species: 0.0, phase: p.suction().min(1.0), digest: 0.0, speed: 0.0 }.write(out);
    }
}

pub fn write_genes(world: &WorldSim, ahead: f32, out: &mut Vec<f32>) {
    out.clear();
    for k in world.pickups.iter().filter(|k| k.active && k.kind == PickupKind::TornOrgan) {
        let at = k.pos + k.vel * ahead;
        out.extend_from_slice(&[k.organ_kind as u8 as f32, at.x, k.y, at.y, k.digest, k.ttl]);
    }
}

pub struct CaptiveMeal {
    pub captor: i32,
    pub pos: Vec2,
    pub digest: f32,
    pub size: f32,
    pub species: f32,
}

pub fn collect_meals(world: &WorldSim, out: &mut Vec<CaptiveMeal>) {
    out.clear();
    for m in &world.primitives {
        if m.active && m.captor != 0 {
            out.push(CaptiveMeal { captor: m.captor, pos: m.pos, digest: m.digest, size: m.radius, species: m.species as u8 as f32 });
        }
    }
    for k in &world.pickups {
        if k.active && k.captor != 0 {
            out.push(CaptiveMeal { captor: k.captor, pos: k.pos, digest: k.digest, size: k.size(), species: k.look() });
        }
    }
}

pub fn write_cached_meals(meals: &[CaptiveMeal], peer: i32, origin: Vec2, neg_s: f32, neg_c: f32, inv_scale: f32, limit: usize, out: &mut Vec<f32>) {
    let start = out.len();
    let mut written = 0;
    for m in meals {
        if m.captor == peer {
            let d = m.pos - origin;
            let ax = (d.x * neg_c - d.y * neg_s) * inv_scale;
            let ay = (d.x * neg_s + d.y * neg_c) * inv_scale;
            out.extend_from_slice(&[ax, ay, m.digest, m.size * inv_scale, m.species]);
            written += 1;
            if written == limit {
                break;
            }
        }
    }
    out.resize(start + limit * MEAL_STRIDE, 0.0);
}

pub fn write_meals(world: &WorldSim, peer: i32, limit: usize, out: &mut Vec<f32>) {
    let Some(p) = world.players.iter().find(|p| p.peer_id == peer) else { return };
    let start = out.len();
    if world.primitives.is_empty() && world.pickups.is_empty() {
        out.resize(start + limit * MEAL_STRIDE, 0.0);
        return;
    }
    let origin = p.body.origin();
    let (neg_s, neg_c) = (-p.body.angle).sin_cos();
    let inv_scale = 1.0 / p.body.scale;
    let prey = world
        .primitives
        .iter()
        .filter(|m| m.active && m.captor == peer)
        .map(|m| (m.pos, m.digest, m.radius, m.species as u8 as f32));
    let food = world.pickups.iter().filter(|k| k.active && k.captor == peer).map(|k| {
        (k.pos, k.digest, k.size(), k.look())
    });
    for (pos, digest, size, species) in prey.chain(food).take(limit) {
        let d = pos - origin;
        let ax = (d.x * neg_c - d.y * neg_s) * inv_scale;
        let ay = (d.x * neg_s + d.y * neg_c) * inv_scale;
        out.extend_from_slice(&[ax, ay, digest, size * inv_scale, species]);
    }
    out.resize(start + limit * MEAL_STRIDE, 0.0);
}
