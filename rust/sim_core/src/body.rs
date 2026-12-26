use crate::fluid::FluidGrid;
use crate::genome::carrier;
use crate::types::*;
use core::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const NODES: usize = 24;
pub const TAIL_POINTS: usize = 11;
pub const SUBSTEP: f32 = 1.0 / 480.0;

const HALF_LENGTH: f32 = 1.12;
const HALF_WIDTH: f32 = 0.64;
const NOSE_TAPER: f32 = 0.17;
pub const ROUNDEST: f32 = 0.78;
pub const LONGEST: f32 = 1.32;

const CORE_SHARE: f32 = 0.34;
const CORE_STIFFNESS: f32 = 95.0;
const CORE_DAMPING: f32 = 5.5;

const CYTOPLASM_DAMPING: f32 = 5.0;

const EDGE_COMPLIANCE: f32 = 2.0e-5;
const AREA_COMPLIANCE: f32 = 4.0e-5;
const SHAPE_RATE: f32 = 26.0;
const ARMOR_SHAPE_RATE: f32 = 210.0;

const PRESSURE_DRAG: f32 = 0.38;
const VISCOUS_NORMAL_DRAG: f32 = 0.14;
const SUCTION_SHARE: f32 = 0.45;
const SKIN_DRAG: f32 = 0.055;
const ARMOR_ROUGHNESS: f32 = 1.5;

const CILIA_TORQUE: f32 = 330.0;
const CILIA_TOP_SPIN: f32 = 8.0;
const CILIA_GIVE: f32 = 2.8;
const CILIA_THRUST: f32 = 3.0;
const BUNDLE_TEMPO: f32 = 0.03;
const TAILLESS_THRUST: f32 = 11.0;
const JET_FORCE: f32 = 46.0;
const AIR_BRAKE: f32 = 2.5;
const COASTING_SPEED: f32 = 1.5;
const BRAKING_THROTTLE: core::ops::RangeInclusive<f32> = -0.25..=0.0;

const WATER_BRAKE: f32 = 4.0;
const BRAKED_SPEED: f32 = 9.0;
const GLIDING_SPEED: f32 = 12.0;
const LEAST_WISH: f32 = 1e-4;
const TAILLESS_CRUISE: f32 = 4.9;
const TAIL_CRUISE: f32 = 4.1;
const STRAFE_PACE: f32 = 0.90;
const FACING_PACE: f32 = 0.10;
const SWIM_RESPONSE: f32 = 22.0;
const SWIM_GRIP: f32 = 5.8;
const HEADWAY: f32 = 0.3;
const WAKE_REACH: f32 = 1.4;
const CHARGE_BURDEN: f32 = 0.45;
const CHARGE_SQUEEZE: f32 = 160.0;

const TAIL_POINT_MASS: f32 = 0.013;
const TAIL_SEGMENT: f32 = 0.38;
const TAIL_NORMAL_DRAG: f32 = 7.0;
const TAIL_AXIAL_DRAG: f32 = 0.11;
const TAIL_BEND_COMPLIANCE: f32 = 2.0e-4;
const TAIL_BEAT_HZ: f32 = 3.3;
const TAIL_IDLE_HZ: f32 = 0.6;
const TAIL_WAVE_STEP: f32 = 0.55;
const TAIL_CURVATURE: f32 = 0.7;
const TAIL_ROOT_SWING: f32 = 0.22;
const TAIL_ITERATIONS: usize = 3;
const RUBBING: f32 = 1.3;
const TRAMPLE_SPEED: f32 = 6.0;
const TRAMPLED_DEPTH: f32 = 0.04;
const TAIL_RUDDER: f32 = -0.15;
const MAX_FLEX: f32 = 0.5;
const TAIL_IDLE_VIGOR: f32 = 0.16;
const TAIL_LEVEL_GRIP: f32 = 0.55;
const TAIL_SCULL_DRAG: f32 = 1.1;
const TAIL_SWEEP: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Node {
    pub pos: Vec2,
    pub prev: Vec2,
    pub vel: Vec2,
    pub mass: f32,
}

#[derive(Clone, Debug)]
pub struct Tail {
    pub mount: f32,
    pub level: u8,
    pub phase: f32,
    pub points: [Node; TAIL_POINTS],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    pub steer: f32,
    pub throttle: f32,
    pub jets: u16,
    pub viscosity: f32,
    pub vigor: f32,
    pub paralysed: bool,
    pub wish: Vec2,
    pub charge: f32,
}

impl Drive {
    fn roams(&self) -> bool {
        !self.paralysed && self.wish.len_sq() > LEAST_WISH
    }

    fn fluidity(&self) -> f32 {
        (2.0 / (1.0 + self.viscosity)).sqrt()
    }
}

impl Tail {
    fn power(&self) -> f32 {
        1.0 + (self.level as f32 - 1.0) * TAIL_LEVEL_GRIP
    }
}

const TAIL_RADIUS: f32 = 0.08;
pub(crate) const COIL_LENGTH: f32 = 0.42;
const ARMOR_THICKNESS: f32 = 0.17;
const WOUND_DEPTH: f32 = 0.46;
const WOUND_SPREAD: f32 = 1.2;
const BREACH: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
pub struct Rod {
    pub slot: usize,
    pub mount: f32,
    normal: Vec2,
    pub length: f32,
    pub radius: f32,
    pub sharp: bool,
    pierces_at: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Latch {
    pub peer: i32,
    pub jaw: f32,
    pub wound: f32,
    pub left: f32,
}

impl OrganKind {
    const fn pierces_at(self) -> f32 {
        if matches!(self, Self::Spike) { PIERCE_SPEED } else { 0.0 }
    }

    pub(crate) const fn rod(self) -> Option<(f32, f32, bool)> {
        match self {
            Self::Spike => Some((0.92, 0.13, true)),
            Self::Mandible => Some((0.62, 0.13, true)),
            Self::Jet => Some((0.34, 0.20, false)),
            Self::Toxin => Some((0.22, 0.22, false)),
            Self::Shock => Some((COIL_LENGTH, 0.14, false)),
            Self::Sucker => Some((0.48, 0.14, false)),
            Self::Needler => Some((0.40, 0.17, false)),
            Self::Reflexor => Some((0.20, 0.20, false)),
            Self::Vacuole => Some((0.24, 0.24, false)),
            Self::Ocellus => Some((0.26, 0.18, false)),
            Self::Plastid => Some((0.16, 0.20, false)),
            Self::Flagellum | Self::Armor | Self::Limb => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SoftBody {
    pub nodes: [Node; NODES],
    pub core: Node,
    pub tails: Vec<Tail>,
    trampled: bool,
    roaming: bool,
    pub rods: Vec<Rod>,
    pub jets: Vec<(usize, f32, f32)>,
    pub latch: Option<Latch>,
    pub armored: [bool; NODES],
    pub wounds: [f32; NODES],
    pub cracks: [f32; NODES],
    plates: Vec<f32>,
    pub scale: f32,
    pub stretch: f32,
    pub com: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub spin: f32,
    pub mass: f32,
    pub inertia: f32,
    target_scale: f32,
    rest: [Vec2; NODES],
    rest_core: Vec2,
    inv_mass: [f32; NODES],
    inv_edge_mass: [f32; NODES],
    inv_mass_total: f32,
    shell_mass: f32,
    inv_shell_mass: f32,
    rest_edge: [f32; NODES],
    rest_area_cached: f32,
    has_armor: bool,
    max_rod_reach: f32,
    cached_stretch: f32,
    cached_wounds: [f32; NODES],
    rest_dirty: bool,
}

static REST_OUTLINE: LazyLock<[Vec2; NODES]> = LazyLock::new(|| core::array::from_fn(|i| rest_outline(node_mount(i))));

pub fn rest_outlines() -> &'static [Vec2; NODES] {
    &REST_OUTLINE
}

#[inline]
fn approx_rcp(x: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ss, _mm_set_ss};
        _mm_cvtss_f32(_mm_rcp_ss(_mm_set_ss(x)))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1.0 / x
    }
}

#[inline]
fn fast_clamped_atan2(y: f32, x: f32) -> f32 {
    const TAN_MAX_FLEX: f32 = 0.5463025;
    if x <= 1e-6 {
        return MAX_FLEX.copysign(y);
    }
    let t = (y * approx_rcp(x)).clamp(-TAN_MAX_FLEX, TAN_MAX_FLEX);
    let t2 = t * t;
    t * (0.9998660 + t2 * (-0.3302995 + t2 * 0.1801410))
}

#[inline]
fn fast_inv_sqrt(x: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
        let y = _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(x)));
        y * (1.5 - 0.5 * x * y * y)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1.0 / x.sqrt()
    }
}

#[inline]
fn fast_atan2(y: f32, x: f32) -> f32 {
    let ax = x.abs();
    let ay = y.abs();
    let denom = ax.max(ay);
    if denom == 0.0 {
        return 0.0;
    }
    let z = ax.min(ay) / denom;
    let z2 = z * z;
    let mut r = z * (0.99997726 + z2 * (-0.33262347 + z2 * (0.19354346 + z2 * (-0.11643287 + z2 * (0.05265332 - 0.01172120 * z2)))));
    if ay > ax {
        r = core::f32::consts::FRAC_PI_2 - r;
    }
    if x < 0.0 {
        r = PI - r;
    }
    r.copysign(y)
}

#[inline]
fn rotate_sc(v: Vec2, s: f32, c: f32) -> Vec2 {
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

#[derive(Clone, Copy)]
struct Aabb {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

impl Aabb {
    #[inline]
    fn of_nodes(nodes: &[Node; NODES]) -> Self {
        let p0 = nodes[0].pos;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (p0.x, p0.x, p0.y, p0.y);
        for n in &nodes[1..] {
            let p = n.pos;
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Self { min_x, max_x, min_y, max_y }
    }

    #[inline]
    fn contains_padded(&self, p: Vec2, pad: f32) -> bool {
        p.x >= self.min_x - pad && p.x <= self.max_x + pad && p.y >= self.min_y - pad && p.y <= self.max_y + pad
    }

    #[inline]
    fn overlaps_padded(&self, other: &Self, pad: f32) -> bool {
        self.max_x + pad >= other.min_x
            && self.min_x - pad <= other.max_x
            && self.max_y + pad >= other.min_y
            && self.min_y - pad <= other.max_y
    }

    #[inline]
    fn of_points(points: &[Node]) -> Self {
        let p0 = points[0].pos;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (p0.x, p0.x, p0.y, p0.y);
        for n in &points[1..] {
            let p = n.pos;
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Self { min_x, max_x, min_y, max_y }
    }

    #[inline]
    fn merge(&mut self, other: Self) {
        self.min_x = self.min_x.min(other.min_x);
        self.max_x = self.max_x.max(other.max_x);
        self.min_y = self.min_y.min(other.min_y);
        self.max_y = self.max_y.max(other.max_y);
    }

    #[inline]
    fn overlaps_segment(&self, a: Vec2, b: Vec2, pad: f32) -> bool {
        a.x.max(b.x) >= self.min_x - pad
            && a.x.min(b.x) <= self.max_x + pad
            && a.y.max(b.y) >= self.min_y - pad
            && a.y.min(b.y) <= self.max_y + pad
    }
}

pub fn rest_outline(mount: f32) -> Vec2 {
    let (s, c) = mount.sin_cos();
    Vec2::new(c * HALF_LENGTH, s * HALF_WIDTH * (1.0 - NOSE_TAPER * c))
}

pub fn rest_normal(mount: f32) -> Vec2 {
    let e = 0.01;
    let t = rest_outline(mount + e) - rest_outline(mount - e);
    -t.perp().normalized()
}

fn mount_nodes(mount: f32) -> (usize, usize, f32) {
    let f = mount.rem_euclid(TAU) / TAU * NODES as f32;
    let i = f as usize % NODES;
    (i, (i + 1) % NODES, f.fract())
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

pub(crate) fn rotate(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

#[derive(Clone, Copy, Debug)]
pub struct DiscContact {
    pub at: Vec2,
    pub normal: Vec2,
    pub closing: f32,
    pub impulse: Vec2,
    pub slide: f32,
    pub blade: Option<usize>,
}

pub fn segment_hits_disc(a: Vec2, b: Vec2, center: Vec2, radius: f32) -> bool {
    let along = b - a;
    let t = ((center - a).dot(along) / along.len_sq().max(1e-9)).clamp(0.0, 1.0);
    (a + along * t - center).len_sq() < radius * radius
}

impl OrganSlot {
    pub fn girth(&self) -> f32 {
        1.0 + (self.level as f32 - 1.0) * 0.09 + (self.potency() - 1.0) * 0.45
    }

    pub fn thrust(&self) -> f32 {
        JET_FORCE * (1.0 + (self.level as f32 - 1.0) * 0.5) * self.potency()
    }
}

impl SoftBody {
    pub fn meet_disc(&mut self, center: Vec2, radius: f32, vel: Vec2, inverse_mass: f32, restitution: f32) -> Option<DiscContact> {
        let blades = (0..self.rods.len()).map(|r| (span(self, &self.rods[r]).1, self.rods[r].radius * self.scale, self.rods[r].sharp.then_some(self.rods[r].slot)));
        let shell = (0..NODES).map(|i| (self.nodes[i].pos, MEMBRANE_SKIN + self.padding_at(i), None));
        let (at, depth, blade) = shell
            .chain(blades)
            .map(|(p, padding, blade)| (p, radius + padding - (p - center).len(), blade))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|deepest| deepest.1 > 0.0)?;
        let normal = (at - center).normalized();
        let share = self.inverse_mass_at(at, normal);
        self.displace(at, normal * (depth / share * 0.8));
        for i in 0..NODES {
            let limit = radius + MEMBRANE_SKIN + self.padding_at(i);
            expel(&mut self.nodes[i].pos, center, limit);
        }
        self.tails.iter_mut().flat_map(|t| &mut t.points).for_each(|n| expel(&mut n.pos, center, radius + TAIL_RADIUS));
        self.measure();
        let relative = self.point_velocity(at) - vel;
        let closing = -relative.dot(normal);
        let slide = relative.dot(normal.perp());
        let impulse = normal * (closing.max(0.0) * (1.0 + restitution) / (share + inverse_mass));
        self.apply_impulse(at, impulse);
        Some(DiscContact { at, normal, closing, impulse, slide, blade })
    }

    pub fn new(pos: Vec2, heading: f32, scale: f32, base_mass: f32, organs: &[OrganSlot]) -> Self {
        let mut body = Self {
            nodes: [Node::default(); NODES],
            core: Node::default(),
            tails: Vec::new(),
            trampled: false,
            roaming: false,
            rods: Vec::new(),
            jets: Vec::new(),
            latch: None,
            armored: [false; NODES],
            wounds: [0.0; NODES],
            cracks: [0.0; NODES],
            plates: Vec::new(),
            scale,
            stretch: 1.0,
            com: pos,
            vel: Vec2::ZERO,
            angle: heading,
            spin: 0.0,
            mass: 1.0,
            inertia: 1.0,
            target_scale: scale,
            rest: [Vec2::ZERO; NODES],
            rest_core: Vec2::ZERO,
            inv_mass: [1.0; NODES],
            inv_edge_mass: [1.0; NODES],
            inv_mass_total: 1.0,
            shell_mass: 1.0,
            inv_shell_mass: 1.0,
            rest_edge: [0.0; NODES],
            rest_area_cached: 0.0,
            has_armor: false,
            max_rod_reach: ARMOR_THICKNESS,
            cached_stretch: 1.0,
            cached_wounds: [0.0; NODES],
            rest_dirty: true,
        };
        body.fit(scale, base_mass, organs);
        for (node, rest) in body.nodes.iter_mut().zip(body.rest) {
            node.pos = pos + rotate(rest, heading);
        }
        body.core.pos = pos + rotate(body.rest_core, heading);
        body.tails.clear();
        body.fit(scale, base_mass, organs);
        body.measure();
        body
    }

    pub fn fit(&mut self, scale: f32, base_mass: f32, organs: &[OrganSlot]) {
        self.target_scale = scale;
        self.core.mass = base_mass * CORE_SHARE;
        for n in &mut self.nodes {
            n.mass = base_mass * (1.0 - CORE_SHARE) / NODES as f32;
        }
        self.armored = [false; NODES];
        let mut damaged = [false; NODES];
        self.plates.clear();
        self.rods.clear();
        self.jets.clear();
        let mut tail_count = 0;
        for (slot, o) in organs.iter().enumerate() {
            let weight = o.mass();
            let carried = carrier(organs, slot).is_some();
            if let (false, Some((length, radius, sharp))) = (carried, o.kind.rod()) {
                let size = o.girth();
                self.rods.push(Rod { slot, mount: o.angle_offset, normal: rest_normal(o.angle_offset), length: length * size, radius: radius * size, sharp, pierces_at: o.kind.pierces_at() });
            }
            match o.kind {
                OrganKind::Armor if !carried => {
                    let covered: Vec<usize> = (0..NODES)
                        .filter(|&i| angle_between(node_mount(i), o.angle_offset) <= o.kind.block_arc())
                        .collect();
                    for &i in &covered {
                        self.nodes[i].mass += weight / covered.len() as f32;
                        self.armored[i] = true;
                        damaged[i] |= o.hp < o.max_hp;
                    }
                    self.plates.push(o.angle_offset);
                    continue;
                }
                OrganKind::Jet if !carried => self.jets.push((slot, o.angle_offset, o.thrust())),
                OrganKind::Flagellum => {
                    self.place_tail(tail_count, o.angle_offset, o.level);
                    tail_count += 1;
                }
                _ => {}
            }
            let (a, b, t) = mount_nodes(o.angle_offset);
            self.nodes[a].mass += weight * (1.0 - t);
            self.nodes[b].mass += weight * t;
        }
        self.tails.truncate(tail_count);
        for (crack, _) in self.cracks.iter_mut().zip(damaged).filter(|(_, damaged)| !damaged) {
            *crack = 0.0;
        }
        self.has_armor = !self.plates.is_empty();
        self.max_rod_reach = self.rods.iter().map(|w| w.length + w.radius).fold(ARMOR_THICKNESS, f32::max);
        let shell_mass: f32 = self.nodes.iter().map(|n| n.mass).sum();
        self.shell_mass = shell_mass;
        self.inv_shell_mass = 1.0 / shell_mass;
        self.mass = self.core.mass + shell_mass;
        self.inv_mass_total = 1.0 / self.mass;
        for i in 0..NODES {
            self.inv_mass[i] = 1.0 / self.nodes[i].mass;
        }
        for i in 0..NODES {
            self.inv_edge_mass[i] = 1.0 / (self.nodes[i].mass + self.nodes[(i + 1) % NODES].mass);
        }
        self.rebuild_rest();
    }

    fn place_tail(&mut self, index: usize, mount: f32, level: u8) {
        if let Some(tail) = self.tails.get_mut(index) {
            tail.mount = mount;
            tail.level = level;
            return;
        }
        let root = self.mount_point(mount);
        let dir = self.tail_dir(mount);
        let mut points = [Node::default(); TAIL_POINTS];
        for (i, p) in points.iter_mut().enumerate() {
            p.pos = root + dir * (i as f32 * TAIL_SEGMENT * self.scale);
            p.vel = self.vel;
            p.mass = TAIL_POINT_MASS;
        }
        let phase = self.tails.first().map_or(0.0, |t| t.phase);
        self.tails.push(Tail { mount, level, phase, points });
    }

    fn rebuild_rest(&mut self) {
        let mut com = Vec2::ZERO;
        let outline = &*REST_OUTLINE;
        let inv_stretch = 1.0 / self.stretch;
        let inv_mass = self.inv_mass_total;
        for (i, r) in self.rest.iter_mut().enumerate() {
            let p = outline[i] * (self.scale * (1.0 - WOUND_DEPTH * self.wounds[i]));
            *r = Vec2::new(p.x * self.stretch, p.y * inv_stretch);
            com += *r * (self.nodes[i].mass * inv_mass);
        }
        for r in &mut self.rest {
            *r = *r - com;
        }
        self.rest_core = -com;
        let mut area = 0.0;
        for i in 0..NODES {
            let j = (i + 1) % NODES;
            self.rest_edge[i] = (self.rest[j] - self.rest[i]).len();
            area += cross(self.rest[i], self.rest[j]);
        }
        self.rest_area_cached = area * 0.5;
        self.cached_stretch = self.stretch;
        self.cached_wounds = self.wounds;
        self.rest_dirty = false;
    }

    pub fn wound(&mut self, mount: f32, severity: f32) {
        gouge(&mut self.wounds, mount, severity);
        self.rest_dirty = true;
    }

    pub fn crack(&mut self, mount: f32, severity: f32) {
        gouge(&mut self.cracks, mount, severity);
    }

    pub fn breached(&self, mount: f32) -> bool {
        mark_at(&self.cracks, mount) > BREACH
    }

    pub fn wound_at(&self, mount: f32) -> f32 {
        mark_at(&self.wounds, mount)
    }

    pub fn max_wound(&self) -> f32 {
        self.wounds.iter().copied().fold(0.0_f32, f32::max)
    }

    fn plated_at(&self, mount: f32) -> bool {
        self.has_armor && !self.breached(mount) && self.plates.iter().any(|p| angle_between(*p, mount) <= OrganKind::Armor.block_arc())
    }

    pub fn heal(&mut self, amount: f32) {
        let mut changed = false;
        for w in &mut self.wounds {
            if *w > 0.0 {
                *w = (*w - amount).max(0.0);
                changed = true;
            }
        }
        if changed {
            self.rest_dirty = true;
        }
    }

    fn padding_at(&self, node: usize) -> f32 {
        if self.armored[node] && self.cracks[node] <= BREACH { ARMOR_THICKNESS * self.scale } else { 0.0 }
    }

    pub fn padding(&self, s: &SurfacePoint) -> f32 {
        self.padding_at(s.edge) * (1.0 - s.t) + self.padding_at((s.edge + 1) % NODES) * s.t
    }

    pub fn from_rest(&self, p: Vec2) -> Vec2 {
        self.origin() + rotate(p * self.scale, self.angle)
    }

    pub fn outline_at(&self, mount: f32) -> Vec2 {
        rotate(self.mount_point(mount) - self.com, -self.angle)
    }

    pub fn origin(&self) -> Vec2 {
        self.com + rotate(self.rest_core, self.angle)
    }

    pub fn to_rest(&self, p: Vec2) -> Vec2 {
        rotate(p - self.origin(), -self.angle) * (1.0 / self.scale)
    }

    pub fn mount_point(&self, mount: f32) -> Vec2 {
        let (a, b, t) = mount_nodes(mount);
        self.nodes[a].pos * (1.0 - t) + self.nodes[b].pos * t
    }

    pub fn coil_tip(&self, mount: f32) -> Vec2 {
        self.mount_point(mount) + self.mount_dir(mount) * (COIL_LENGTH * self.scale)
    }

    pub fn spark_gap(&self, coils: &[f32], target: Vec2) -> Vec2 {
        coils
            .iter()
            .map(|&mount| self.coil_tip(mount))
            .filter(|tip| self.entry(target, *tip).is_none())
            .min_by(|a, b| (*a - target).len_sq().total_cmp(&(*b - target).len_sq()))
            .unwrap_or_else(|| self.nearest_surface(target).point)
    }

    pub fn mount_velocity(&self, mount: f32) -> Vec2 {
        let (a, b, t) = mount_nodes(mount);
        self.nodes[a].vel * (1.0 - t) + self.nodes[b].vel * t
    }

    pub fn mount_dir(&self, mount: f32) -> Vec2 {
        self.lean(rest_normal(mount))
    }

    fn tail_dir(&self, mount: f32) -> Vec2 {
        let out = rest_normal(mount);
        let astern = crate::world::wrap_angle(PI - out.angle());
        self.lean(rotate(out, astern.clamp(-TAIL_SWEEP, TAIL_SWEEP)))
    }

    fn lean(&self, n: Vec2) -> Vec2 {
        rotate(Vec2::new(n.x / self.stretch, n.y * self.stretch).normalized(), self.angle)
    }

    pub fn point_velocity(&self, p: Vec2) -> Vec2 {
        self.vel + (p - self.com).perp() * self.spin
    }

    pub fn rubs(&self, other: &SoftBody) -> bool {
        (self.com - other.com).len() < self.reach() + other.reach()
            && other.nodes.iter().any(|n| self.nearest_surface(n.pos).distance < RUBBING * self.scale)
    }

    pub fn reach(&self) -> f32 {
        (HALF_LENGTH * 1.25 * self.stretch.max(1.0) + self.max_rod_reach) * self.scale
    }

    fn tail_reach(&self) -> f32 {
        if self.tails.is_empty() { 0.0 } else { (HALF_LENGTH * 1.25 * self.stretch.max(1.0) + TAIL_SEGMENT * TAIL_POINTS as f32 * 1.5) * self.scale }
    }

    #[inline]
    fn max_padding(&self) -> f32 {
        if self.has_armor { ARMOR_THICKNESS * self.scale } else { 0.0 }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        let mut inside = false;
        let mut j = NODES - 1;
        for i in 0..NODES {
            let (a, b) = (self.nodes[i].pos, self.nodes[j].pos);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    pub(crate) fn beyond_rim(&self, p: Vec2, clearance: f32) -> Vec2 {
        let out = (p - self.com).normalized();
        let rim = (0..NODES).filter_map(|i| {
            let (a, side) = (self.nodes[i].pos - self.com, self.nodes[(i + 1) % NODES].pos - self.nodes[i].pos);
            let turn = cross(out, side);
            let along = cross(a, out) / turn;
            (0.0..=1.0).contains(&along).then_some(cross(a, side) / turn)
        });
        let least = rim.fold(0.0, f32::max) + clearance;
        if (p - self.com).len_sq() < least * least { self.com + out * least } else { p }
    }

    pub fn nearest_surface(&self, p: Vec2) -> SurfacePoint {
        let mut best_edge = 0;
        let mut best_t = 0.0;
        let mut best_point = self.nodes[0].pos;
        let mut best_d2 = f32::INFINITY;
        for i in 0..NODES {
            let a = self.nodes[i].pos;
            let b = self.nodes[(i + 1) % NODES].pos;
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.len_sq().max(1e-9)).max(0.0).min(1.0);
            let pt = a + ab * t;
            let d2 = (p - pt).len_sq();
            if d2 < best_d2 {
                best_d2 = d2;
                best_edge = i;
                best_t = t;
                best_point = pt;
            }
        }
        let side = self.nodes[(best_edge + 1) % NODES].pos - self.nodes[best_edge].pos;
        SurfacePoint {
            edge: best_edge,
            t: best_t,
            point: best_point,
            normal: -side.perp().normalized(),
            distance: best_d2.sqrt(),
        }
    }

    pub(crate) fn entry(&self, root: Vec2, tip: Vec2) -> Option<SurfacePoint> {
        let aabb = Aabb::of_nodes(&self.nodes);
        if !aabb.overlaps_segment(root, tip, self.max_padding() + 1e-4) {
            return None;
        }
        let ray = tip - root;
        let shell: [Vec2; NODES] = if self.has_armor {
            core::array::from_fn(|i| {
                let pad = self.padding_at(i);
                if pad > 0.0 {
                    let along = self.nodes[(i + 1) % NODES].pos - self.nodes[(i + NODES - 1) % NODES].pos;
                    self.nodes[i].pos - along.perp().normalized() * pad
                } else {
                    self.nodes[i].pos
                }
            })
        } else {
            core::array::from_fn(|i| self.nodes[i].pos)
        };
        let mut best: Option<(usize, f32, f32, Vec2)> = None;
        for edge in 0..NODES {
            let start = shell[edge];
            let side = shell[(edge + 1) % NODES] - start;
            let raw_normal = -side.perp();
            if ray.dot(raw_normal) >= 0.0 {
                continue;
            }
            let turn = cross(ray, side);
            let rel = start - root;
            let inv_turn = 1.0 / turn;
            let s = cross(rel, side) * inv_turn;
            if !(0.0..1.0).contains(&s) {
                continue;
            }
            let t = cross(rel, ray) * inv_turn;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            if best.is_none_or(|b| s < b.1) {
                best = Some((edge, s, t, raw_normal));
            }
        }
        let (edge, s, t, raw_normal) = best?;
        Some(SurfacePoint {
            edge,
            t,
            point: root + ray * s,
            normal: raw_normal.normalized(),
            distance: ray.len() * (1.0 - s),
        })
    }

    pub fn area(&self) -> f32 {
        (0..NODES).map(|i| cross(self.nodes[i].pos, self.nodes[(i + 1) % NODES].pos)).sum::<f32>() * 0.5
    }

    pub fn rest_area(&self) -> f32 {
        if self.rest_dirty || self.stretch != self.cached_stretch || self.wounds != self.cached_wounds {
            (0..NODES).map(|i| cross(self.rest[i], self.rest[(i + 1) % NODES])).sum::<f32>() * 0.5
        } else {
            self.rest_area_cached
        }
    }

    pub fn momentum(&self) -> Vec2 {
        let mut p = Vec2::ZERO;
        self.each_node(|n| p += n.vel * n.mass);
        p
    }

    pub fn angular_momentum(&self) -> f32 {
        let mut l = 0.0;
        self.each_node(|n| l += cross(n.pos, n.vel) * n.mass);
        l
    }

    pub fn kinetic_energy(&self) -> f32 {
        let mut e = 0.0;
        self.each_node(|n| e += 0.5 * n.mass * n.vel.len_sq());
        e
    }

    fn each_node(&self, mut f: impl FnMut(&Node)) {
        self.nodes.iter().chain(core::iter::once(&self.core)).for_each(&mut f);
        self.tails.iter().flat_map(|t| &t.points).for_each(&mut f);
    }

    fn each_node_mut(&mut self, mut f: impl FnMut(&mut Node)) {
        self.nodes.iter_mut().chain(core::iter::once(&mut self.core)).for_each(&mut f);
        self.tails.iter_mut().flat_map(|t| &mut t.points).for_each(&mut f);
    }

    pub fn align(&mut self, pos: Vec2, vel: Vec2, heading: f32, spin: f32) {
        let turn = crate::world::wrap_angle(heading - self.angle);
        let shift = pos - self.com;
        let boost = vel - self.vel;
        let twist = spin - self.spin;
        if turn == 0.0 && shift == Vec2::ZERO && boost == Vec2::ZERO && twist == 0.0 {
            return;
        }
        let com = self.com;
        self.each_node_mut(|n| {
            let r = rotate(n.pos - com, turn);
            n.pos = pos + r;
            n.vel = rotate(n.vel, turn) + boost + r.perp() * twist;
        });
        self.measure();
    }

    pub(crate) fn measure(&mut self) {
        let inv = self.inv_mass_total;
        let core_w = self.core.mass * inv;
        let mut com = self.core.pos * core_w;
        let mut vel = self.core.vel * core_w;
        for n in &self.nodes {
            let w = n.mass * inv;
            com += n.pos * w;
            vel += n.vel * w;
        }
        let core_arm = self.core.pos - com;
        let mut inertia = self.core.mass * core_arm.len_sq();
        let mut momentum = self.core.mass * cross(core_arm, self.core.vel - vel);
        let (mut sin, mut cos) = (0.0, 0.0);
        for (n, q) in self.nodes.iter().zip(self.rest) {
            let r = n.pos - com;
            let m = n.mass;
            inertia += m * r.len_sq();
            momentum += m * cross(r, n.vel - vel);
            sin += m * cross(q, r);
            cos += m * q.dot(r);
        }
        self.com = com;
        self.vel = vel;
        self.inertia = inertia;
        self.spin = momentum / inertia;
        self.angle = fast_atan2(sin, cos);
    }

    pub fn apply_impulse_at_mount(&mut self, mount: f32, impulse: Vec2) {
        let (a, b, t) = mount_nodes(mount);
        let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
        let omt = 1.0 - t;
        let k = omt * omt * wa + t * t * wb;
        let local_share = (0.15 / (k * self.mass)).min(1.0);
        self.nodes[a].vel += impulse * (omt * wa * local_share);
        self.nodes[b].vel += impulse * (t * wb * local_share);
        self.apply_impulse(self.mount_point(mount), impulse * (1.0 - local_share));
    }

    pub fn apply_impulse(&mut self, at: Vec2, impulse: Vec2) {
        let dv = impulse * self.inv_mass_total;
        let dw = cross(at - self.com, impulse) / self.inertia;
        let com = self.com;
        for n in &mut self.nodes {
            n.vel += dv + (n.pos - com).perp() * dw;
        }
        self.core.vel += dv + (self.core.pos - com).perp() * dw;
        self.vel += dv;
        self.spin += dw;
    }

    pub fn inverse_mass_at(&self, at: Vec2, dir: Vec2) -> f32 {
        let arm = cross(at - self.com, dir);
        self.inv_mass_total + arm * arm / self.inertia
    }

    fn displace(&mut self, at: Vec2, push: Vec2) {
        let dx = push * self.inv_mass_total;
        let da = cross(at - self.com, push) / self.inertia;
        let com = self.com;
        for n in &mut self.nodes {
            n.pos += dx + (n.pos - com).perp() * da;
        }
        self.core.pos += dx + (self.core.pos - com).perp() * da;
        self.com += dx;
    }

    #[inline]
    fn edge_softness(&self, s: &SurfacePoint) -> f32 {
        let omt = 1.0 - s.t;
        omt * omt * self.inv_mass[s.edge] + s.t * s.t * self.inv_mass[(s.edge + 1) % NODES]
    }

    fn push_edge(&mut self, s: &SurfacePoint, from: Vec2, push: Vec2) {
        let next = (s.edge + 1) % NODES;
        self.nodes[s.edge].pos += push * ((1.0 - s.t) * self.inv_mass[s.edge]);
        self.nodes[next].pos += push * (s.t * self.inv_mass[next]);
        self.com += push * self.inv_mass_total;
        self.turn(cross(from - s.point, push) / self.inertia);
    }

    #[inline]
    fn turn(&mut self, angle: f32) {
        let com = self.com;
        for n in &mut self.nodes {
            n.pos += (n.pos - com).perp() * angle;
        }
        self.core.pos += (self.core.pos - com).perp() * angle;
    }

    fn apply_forces(
        &mut self,
        drive: &Drive,
        fluid: &mut FluidGrid,
        h: f32,
        sc: &StepConstants,
        ac: &mut ActorCache,
        tail_flow: &[[Vec2; TAIL_POINTS]],
        tail_push: &mut [[Vec2; TAIL_POINTS]],
    ) {
        if ac.scale_moving {
            self.scale += (self.target_scale - self.scale) * sc.scale_alpha;
            self.rebuild_rest();
            ac.refresh_rest(self, sc);
        }

        let (angle_s, angle_c) = self.angle.sin_cos();
        let forward = Vec2::new(angle_c, angle_s);
        let steer = ((drive.steer * drive.vigor * CILIA_TOP_SPIN - self.spin) * (1.0 / CILIA_GIVE)).clamp(-1.0, 1.0) * ac.effort;

        let cilia_thrust = ac.throttle * ac.paddling / (HALF_LENGTH * 4.0 * self.scale);
        let visc_h = drive.viscosity * h;
        let calm = fluid.calm_water;
        let mut resistance = Vec2::ZERO;

        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        {
            use core::arch::x86_64::*;
            let mut px = [0.0_f32; NODES + 1];
            let mut py = [0.0_f32; NODES + 1];
            let mut vx = [0.0_f32; NODES + 1];
            let mut vy = [0.0_f32; NODES + 1];
            let mut fx = [0.0_f32; NODES];
            let mut fy = [0.0_f32; NODES];
            for i in 0..NODES {
                px[i] = self.nodes[i].pos.x;
                py[i] = self.nodes[i].pos.y;
                vx[i] = self.nodes[i].vel.x;
                vy[i] = self.nodes[i].vel.y;
                if !calm {
                    fx[i] = ac.edge_flow[i].x;
                    fy[i] = ac.edge_flow[i].y;
                }
            }
            px[NODES] = px[0];
            py[NODES] = py[0];
            vx[NODES] = vx[0];
            vy[NODES] = vy[0];

            let cilia_spin = if steer != 0.0 {
                let mut area2 = 0.0;
                for i in 0..NODES {
                    area2 += px[i] * py[i + 1] - py[i] * px[i + 1];
                }
                steer * CILIA_TORQUE * self.mass / area2
            } else {
                0.0
            };

            let mut push_x = [0.0_f32; NODES];
            let mut push_y = [0.0_f32; NODES];
            let mut drag_x = [0.0_f32; NODES];
            let mut drag_y = [0.0_f32; NODES];

            unsafe {
                let vhalf = _mm256_set1_ps(0.5);
                let veps = _mm256_set1_ps(1e-10);
                let vzero = _mm256_setzero_ps();
                let vsign = _mm256_set1_ps(-0.0);
                let vone = _mm256_set1_ps(1.0);
                let vsuction = _mm256_set1_ps(SUCTION_SHARE);
                let vpress = _mm256_set1_ps(PRESSURE_DRAG);
                let vvisc_n = _mm256_set1_ps(VISCOUS_NORMAL_DRAG);
                let vskin = _mm256_set1_ps(SKIN_DRAG);
                let vvisc_h = _mm256_set1_ps(visc_h);
                let vcspin = _mm256_set1_ps(cilia_spin);
                let vcthrust = _mm256_set1_ps(cilia_thrust);
                let vfwd_x = _mm256_set1_ps(forward.x);
                let vfwd_y = _mm256_set1_ps(forward.y);
                let vh = _mm256_set1_ps(h);

                let mut i = 0;
                while i < NODES {
                    let dx = _mm256_sub_ps(_mm256_loadu_ps(px.as_ptr().add(i + 1)), _mm256_loadu_ps(px.as_ptr().add(i)));
                    let dy = _mm256_sub_ps(_mm256_loadu_ps(py.as_ptr().add(i + 1)), _mm256_loadu_ps(py.as_ptr().add(i)));
                    let snx = dy;
                    let sny = _mm256_xor_ps(dx, vsign);
                    let len_sq = _mm256_max_ps(_mm256_fmadd_ps(snx, snx, _mm256_mul_ps(sny, sny)), veps);
                    let inv_len0 = _mm256_rsqrt_ps(len_sq);
                    let inv_len = _mm256_mul_ps(inv_len0, _mm256_fnmadd_ps(_mm256_mul_ps(vhalf, len_sq), _mm256_mul_ps(inv_len0, inv_len0), _mm256_set1_ps(1.5)));
                    let length = _mm256_mul_ps(len_sq, inv_len);
                    let nx = _mm256_mul_ps(snx, inv_len);
                    let ny = _mm256_mul_ps(sny, inv_len);
                    let tx = _mm256_xor_ps(ny, vsign);
                    let ty = nx;

                    let evx = _mm256_mul_ps(_mm256_add_ps(_mm256_loadu_ps(vx.as_ptr().add(i)), _mm256_loadu_ps(vx.as_ptr().add(i + 1))), vhalf);
                    let evy = _mm256_mul_ps(_mm256_add_ps(_mm256_loadu_ps(vy.as_ptr().add(i)), _mm256_loadu_ps(vy.as_ptr().add(i + 1))), vhalf);
                    let sx = if calm { evx } else { _mm256_sub_ps(evx, _mm256_loadu_ps(fx.as_ptr().add(i))) };
                    let sy = if calm { evy } else { _mm256_sub_ps(evy, _mm256_loadu_ps(fy.as_ptr().add(i))) };

                    let slip_n = _mm256_fmadd_ps(sx, nx, _mm256_mul_ps(sy, ny));
                    let slip_t = _mm256_fmadd_ps(sx, tx, _mm256_mul_ps(sy, ty));
                    let face = _mm256_blendv_ps(vsuction, vone, _mm256_cmp_ps(slip_n, vzero, _CMP_GT_OQ));
                    let rough = _mm256_loadu_ps(ac.edge_rough.as_ptr().add(i));
                    let inv_em = _mm256_loadu_ps(self.inv_edge_mass.as_ptr().add(i));
                    let wetted = _mm256_mul_ps(_mm256_mul_ps(length, rough), vvisc_h);
                    let abs_sn = _mm256_andnot_ps(vsign, slip_n);
                    let rn = _mm256_mul_ps(_mm256_mul_ps(_mm256_fmadd_ps(vpress, abs_sn, vvisc_n), face), wetted);
                    let rt = _mm256_mul_ps(vskin, wetted);
                    let kn = _mm256_mul_ps(_mm256_xor_ps(slip_n, vsign), _mm256_mul_ps(rn, _mm256_rcp_ps(_mm256_fmadd_ps(rn, inv_em, vone))));
                    let kt = _mm256_mul_ps(_mm256_xor_ps(slip_t, vsign), _mm256_mul_ps(rt, _mm256_rcp_ps(_mm256_fmadd_ps(rt, inv_em, vone))));

                    let drx = _mm256_fmadd_ps(nx, kn, _mm256_mul_ps(tx, kt));
                    let dry = _mm256_fmadd_ps(ny, kn, _mm256_mul_ps(ty, kt));
                    let t_dot_f = _mm256_fmadd_ps(tx, vfwd_x, _mm256_mul_ps(ty, vfwd_y));
                    let c_mag = _mm256_mul_ps(_mm256_fmadd_ps(vcthrust, t_dot_f, vcspin), _mm256_mul_ps(length, vh));
                    let pshx = _mm256_fmadd_ps(tx, c_mag, drx);
                    let pshy = _mm256_fmadd_ps(ty, c_mag, dry);

                    _mm256_storeu_ps(drag_x.as_mut_ptr().add(i), drx);
                    _mm256_storeu_ps(drag_y.as_mut_ptr().add(i), dry);
                    _mm256_storeu_ps(push_x.as_mut_ptr().add(i), pshx);
                    _mm256_storeu_ps(push_y.as_mut_ptr().add(i), pshy);
                    i += 8;
                }
            }
            for i in 0..NODES {
                let j = (i + 1) % NODES;
                resistance.x += drag_x[i];
                resistance.y += drag_y[i];
                let push = Vec2::new(push_x[i], push_y[i]);
                self.nodes[i].vel += push * (0.5 * self.inv_mass[i]);
                self.nodes[j].vel += push * (0.5 * self.inv_mass[j]);
                if !calm {
                    ac.edge_push[i] += -push;
                }
            }
        }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        {
            let cilia_spin = if steer != 0.0 {
                let mut area2 = 0.0;
                for i in 0..NODES {
                    area2 += cross(self.nodes[i].pos, self.nodes[(i + 1) % NODES].pos);
                }
                steer * CILIA_TORQUE * self.mass / area2
            } else {
                0.0
            };
            for i in 0..NODES {
                let j = (i + 1) % NODES;
                let scaled_normal = -(self.nodes[j].pos - self.nodes[i].pos).perp();
                let len_sq = scaled_normal.len_sq();
                let (length, inv_len) = if len_sq > 1e-10 {
                    let inv = fast_inv_sqrt(len_sq);
                    (len_sq * inv, inv)
                } else {
                    (1e-5, 1e5)
                };
                let normal = scaled_normal * inv_len;
                let tangent = normal.perp();
                let edge_vel = (self.nodes[i].vel + self.nodes[j].vel) * 0.5;
                let slip = if calm { edge_vel } else { edge_vel - ac.edge_flow[i] };
                let inv_em = self.inv_edge_mass[i];

                let slip_n = slip.dot(normal);
                let slip_t = slip.dot(tangent);
                let face = if slip_n > 0.0 { 1.0 } else { SUCTION_SHARE };
                let wetted = length * ac.edge_rough[i] * visc_h;
                let resist_n = (PRESSURE_DRAG * slip_n.abs() + VISCOUS_NORMAL_DRAG) * face * wetted;
                let resist_t = SKIN_DRAG * wetted;
                let drag = normal * (-slip_n * resist_n * approx_rcp(1.0 + resist_n * inv_em))
                    + tangent * (-slip_t * resist_t * approx_rcp(1.0 + resist_t * inv_em));

                let cilia = tangent * ((cilia_spin + cilia_thrust * tangent.dot(forward)) * length * h);

                resistance += drag;
                let push = drag + cilia;
                self.nodes[i].vel += push * (0.5 * self.inv_mass[i]);
                self.nodes[j].vel += push * (0.5 * self.inv_mass[j]);
                if !calm {
                    ac.edge_push[i] += -push;
                }
            }
        }

        let core_force = (self.com + rotate_sc(self.rest_core, angle_s, angle_c) - self.core.pos) * (CORE_STIFFNESS * self.core.mass)
            + (self.vel - self.core.vel) * (CORE_DAMPING * self.core.mass);
        self.core.vel += core_force * (h / self.core.mass);
        let shell_center = (self.com * self.mass - self.core.pos * self.core.mass) * self.inv_shell_mass;
        let core_arm_sq = (self.core.pos - self.com).len_sq();
        let shell_arm_sq = (shell_center - self.com).len_sq();
        let shell_inertia = (self.inertia - self.core.mass * core_arm_sq - self.shell_mass * shell_arm_sq).max(1e-6);
        let recoil = core_force * (-h * self.inv_shell_mass);
        let twist = cross(self.core.pos - shell_center, core_force) * -h / shell_inertia;
        for n in &mut self.nodes {
            n.vel += recoil + (n.pos - shell_center).perp() * twist;
        }

        if !drive.paralysed && drive.jets != 0 {
            for k in 0..self.jets.len() {
                let (slot, mount, force) = self.jets[k];
                if drive.jets & (1 << slot) != 0 {
                    let out = self.mount_dir(mount);
                    let nozzle = self.mount_point(mount);
                    self.apply_impulse_at_mount(mount, out * (-force * h));
                    if !calm {
                        fluid.push(nozzle + out * (0.7 * self.scale), out * (force * h));
                    }
                }
            }
        }

        if !drive.paralysed && drive.charge > 0.0 {
            self.coil_back(forward, drive.charge, h);
        }

        let coasting = drive.throttle == 0.0 && self.vel.dot(forward) > COASTING_SPEED;
        self.roaming = ac.roams || self.roaming && drive.throttle == 0.0;
        if ac.roams {
            self.swim(drive, forward, resistance, h, ac);
        } else if !drive.paralysed && self.roaming {
            let calm_factor = ((GLIDING_SPEED - self.vel.len()) / (GLIDING_SPEED - BRAKED_SPEED)).clamp(0.0, 1.0);
            if calm_factor > 0.0 {
                let stroke = self.vel * ((-WATER_BRAKE * calm_factor * h).exp() - 1.0);
                self.row_cached(stroke, Vec2::ZERO, ac);
            }
        } else if !drive.paralysed && !coasting && BRAKING_THROTTLE.contains(&drive.throttle) {
            self.row_cached(self.vel * sc.air_brake_factor, Vec2::ZERO, ac);
        }

        if !self.tails.is_empty() {
            let carried = if ac.roams { self.vel } else { Vec2::ZERO };
            let tail_base = ac.tail_fluid_offset;
            for (k, tail) in self.tails.iter_mut().enumerate() {
                tail.phase += ac.tail_phase_step;
                let (axial, normal) = ac.tail_drag[k];
                let cached = k < ac.tail_count;
                for i in 1..TAIL_POINTS {
                    let ahead = tail.points[(i + 1).min(TAIL_POINTS - 1)].pos;
                    let diff = ahead - tail.points[i - 1].pos;
                    let d2 = diff.len_sq();
                    let axis = if d2 > 1e-10 { diff * fast_inv_sqrt(d2) } else { Vec2::ZERO };
                    let side = axis.perp();
                    let p = &mut tail.points[i];
                    if calm {
                        let slip = p.vel - carried;
                        let (along, across) = (slip.dot(axis), slip.dot(side));
                        p.vel += axis * (-along * axial) + side * (-across * normal);
                    } else if cached {
                        let slip = p.vel - carried - tail_flow[tail_base + k][i];
                        let (along, across) = (slip.dot(axis), slip.dot(side));
                        let dv = axis * (-along * axial) + side * (-across * normal);
                        p.vel += dv;
                        tail_push[tail_base + k][i] += dv * -p.mass;
                    } else {
                        let (ci, cw) = fluid.locate_weights(p.pos);
                        let slip = p.vel - carried - fluid.sample_at(ci, cw);
                        let (along, across) = (slip.dot(axis), slip.dot(side));
                        let dv = axis * (-along * axial) + side * (-across * normal);
                        p.vel += dv;
                        fluid.push_at(ci, cw, dv * -p.mass);
                    }
                }
            }
        }
    }

    fn pace(&self, drive: &Drive) -> f32 {
        let tails = self.tails.iter().map(Tail::power).sum::<f32>().sqrt();
        drive.vigor * drive.fluidity() * (TAILLESS_CRUISE + TAIL_CRUISE * tails) * (1.0 - CHARGE_BURDEN * drive.charge)
    }

    fn swim(&mut self, drive: &Drive, forward: Vec2, resistance: Vec2, h: f32, ac: &mut ActorCache) {
        let course = ac.wish_dir;
        let pace = ac.pace;
        let lag = drive.wish * (pace * (STRAFE_PACE + FACING_PACE * course.dot(forward))) - self.vel;
        let ahead = lag.dot(course);
        let push = lag - course * ahead.min(0.0);
        let headwind = (-resistance.dot(course)).max(0.0) * self.inv_mass_total;
        let stroke = (push * SWIM_RESPONSE).clamp_len(SWIM_GRIP * pace) * h + course * (headwind * (ahead * (1.0 / HEADWAY)).clamp(0.0, 1.0));
        self.row_cached(stroke, course * (-WAKE_REACH * self.scale), ac);
    }

    fn row_cached(&mut self, stroke: Vec2, wake: Vec2, ac: &mut ActorCache) {
        for n in &mut self.nodes {
            n.vel += stroke;
        }
        self.core.vel += stroke;
        let mut tail_mass = 0.0;
        for t in &mut self.tails {
            for n in &mut t.points {
                n.vel += stroke;
                tail_mass += n.mass;
            }
        }
        ac.wake_push += stroke * -(self.mass + tail_mass);
        ac.wake_offset = wake;
    }

    fn coil_back(&mut self, forward: Vec2, charge: f32, h: f32) {
        let com = self.com;
        let k = -CHARGE_SQUEEZE * charge * h;
        for n in &mut self.nodes {
            n.vel += forward * ((n.pos - com).dot(forward) * k);
        }
        self.core.vel += forward * ((self.core.pos - com).dot(forward) * k);
    }

    fn integrate(&mut self, h: f32) {
        for n in &mut self.nodes {
            n.prev = n.pos;
            n.pos += n.vel * h;
        }
        self.core.prev = self.core.pos;
        self.core.pos += self.core.vel * h;
        for t in &mut self.tails {
            for n in &mut t.points {
                n.prev = n.pos;
                n.pos += n.vel * h;
            }
        }
    }

    fn solve_shape(&mut self, drive: &Drive, sc: &StepConstants, ac: &ActorCache) -> bool {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        let (angle_s, angle_c) = self.solve_shape_avx2(sc, ac);
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        let (angle_s, angle_c) = {
            for i in 0..NODES {
                let j = (i + 1) % NODES;
                let d = self.nodes[j].pos - self.nodes[i].pos;
                let d2 = d.len_sq();
                let factor = if d2 > 1e-12 {
                    (1.0 - self.rest_edge[i] * fast_inv_sqrt(d2)) * ac.edge_inv_denom[i]
                } else {
                    0.0
                };
                let push = d * factor;
                self.nodes[i].pos += push * self.inv_mass[i];
                self.nodes[j].pos += push * -self.inv_mass[j];
            }

            let mut area2 = 0.0;
            let mut gradient = [Vec2::ZERO; NODES];
            let mut denominator = 0.0;
            for i in 0..NODES {
                let prev = self.nodes[(i + NODES - 1) % NODES].pos;
                let cur = self.nodes[i].pos;
                let next = self.nodes[(i + 1) % NODES].pos;
                area2 += cross(cur, next);
                let g = (next - prev).perp() * -0.5;
                gradient[i] = g;
                denominator += g.len_sq() * self.inv_mass[i];
            }
            let excess = area2 * 0.5 - self.rest_area_cached;
            let lambda = -excess * approx_rcp(denominator + sc.area_compliance);
            for i in 0..NODES {
                self.nodes[i].pos += gradient[i] * (lambda * self.inv_mass[i]);
            }

            self.solve_rest_pose(ac)
        };
        if !self.tails.is_empty() {
            self.solve_tails(drive, sc, ac, angle_s, angle_c)
        } else {
            false
        }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    fn solve_shape_avx2(&mut self, sc: &StepConstants, ac: &ActorCache) -> (f32, f32) {
        use core::arch::x86_64::*;

        #[inline]
        unsafe fn hsum256(v: __m256) -> f32 {
            unsafe {
                let hi = _mm256_extractf128_ps(v, 1);
                let lo = _mm256_castps256_ps128(v);
                let s = _mm_add_ps(lo, hi);
                let shuf = _mm_movehdup_ps(s);
                let s2 = _mm_add_ps(s, shuf);
                let s3 = _mm_add_ss(s2, _mm_movehl_ps(shuf, s2));
                _mm_cvtss_f32(s3)
            }
        }

        let mut px = [0.0_f32; NODES + 2];
        let mut py = [0.0_f32; NODES + 2];
        for i in 0..NODES {
            px[i + 1] = self.nodes[i].pos.x;
            py[i + 1] = self.nodes[i].pos.y;
        }

        for i in 0..NODES {
            let j = (i + 1) % NODES;
            let dx = px[j + 1] - px[i + 1];
            let dy = py[j + 1] - py[i + 1];
            let d2 = dx * dx + dy * dy;
            if d2 > 1e-12 {
                let factor = (1.0 - self.rest_edge[i] * fast_inv_sqrt(d2)) * ac.edge_inv_denom[i];
                let fx = dx * factor;
                let fy = dy * factor;
                let wi = self.inv_mass[i];
                let wj = self.inv_mass[j];
                px[i + 1] += fx * wi;
                py[i + 1] += fy * wi;
                px[j + 1] -= fx * wj;
                py[j + 1] -= fy * wj;
            }
        }

        unsafe {
            let vhalf = _mm256_set1_ps(0.5);

            px[0] = px[NODES];
            py[0] = py[NODES];
            px[NODES + 1] = px[1];
            py[NODES + 1] = py[1];

            let mut gx = [0.0_f32; NODES];
            let mut gy = [0.0_f32; NODES];
            let mut varea2 = _mm256_setzero_ps();
            let mut vdenom = _mm256_setzero_ps();
            let vnhalf = _mm256_set1_ps(-0.5);
            let mut i = 0;
            while i < NODES {
                let prev_x = _mm256_loadu_ps(px.as_ptr().add(i));
                let prev_y = _mm256_loadu_ps(py.as_ptr().add(i));
                let cur_x = _mm256_loadu_ps(px.as_ptr().add(i + 1));
                let cur_y = _mm256_loadu_ps(py.as_ptr().add(i + 1));
                let next_x = _mm256_loadu_ps(px.as_ptr().add(i + 2));
                let next_y = _mm256_loadu_ps(py.as_ptr().add(i + 2));
                varea2 = _mm256_add_ps(varea2, _mm256_fmsub_ps(cur_x, next_y, _mm256_mul_ps(cur_y, next_x)));
                let vx = _mm256_mul_ps(_mm256_sub_ps(next_y, prev_y), vhalf);
                let vy = _mm256_mul_ps(_mm256_sub_ps(next_x, prev_x), vnhalf);
                _mm256_storeu_ps(gx.as_mut_ptr().add(i), vx);
                _mm256_storeu_ps(gy.as_mut_ptr().add(i), vy);
                let g2 = _mm256_fmadd_ps(vx, vx, _mm256_mul_ps(vy, vy));
                vdenom = _mm256_fmadd_ps(g2, _mm256_loadu_ps(self.inv_mass.as_ptr().add(i)), vdenom);
                i += 8;
            }
            let excess = hsum256(varea2) * 0.5 - self.rest_area_cached;
            let lambda = -excess / (hsum256(vdenom) + sc.area_compliance);
            let vlam = _mm256_set1_ps(lambda);

            let mut vcx = _mm256_setzero_ps();
            let mut vcy = _mm256_setzero_ps();
            let mut i = 0;
            while i < NODES {
                let k = _mm256_mul_ps(vlam, _mm256_loadu_ps(self.inv_mass.as_ptr().add(i)));
                let nx = _mm256_fmadd_ps(_mm256_loadu_ps(gx.as_ptr().add(i)), k, _mm256_loadu_ps(px.as_ptr().add(i + 1)));
                let ny = _mm256_fmadd_ps(_mm256_loadu_ps(gy.as_ptr().add(i)), k, _mm256_loadu_ps(py.as_ptr().add(i + 1)));
                _mm256_storeu_ps(px.as_mut_ptr().add(i + 1), nx);
                _mm256_storeu_ps(py.as_mut_ptr().add(i + 1), ny);
                let rw = _mm256_loadu_ps(ac.rest_w.as_ptr().add(i));
                vcx = _mm256_fmadd_ps(nx, rw, vcx);
                vcy = _mm256_fmadd_ps(ny, rw, vcy);
                i += 8;
            }
            let cx = hsum256(vcx);
            let cy = hsum256(vcy);
            let vcx_b = _mm256_set1_ps(cx);
            let vcy_b = _mm256_set1_ps(cy);

            let mut vsin = _mm256_setzero_ps();
            let mut vcos = _mm256_setzero_ps();
            let mut i = 0;
            while i < NODES {
                let rx = _mm256_sub_ps(_mm256_loadu_ps(px.as_ptr().add(i + 1)), vcx_b);
                let ry = _mm256_sub_ps(_mm256_loadu_ps(py.as_ptr().add(i + 1)), vcy_b);
                let qx = _mm256_loadu_ps(ac.rest_qx.as_ptr().add(i));
                let qy = _mm256_loadu_ps(ac.rest_qy.as_ptr().add(i));
                let pull = _mm256_loadu_ps(ac.rest_pull.as_ptr().add(i));
                vsin = _mm256_fmadd_ps(pull, _mm256_fmsub_ps(qx, ry, _mm256_mul_ps(qy, rx)), vsin);
                vcos = _mm256_fmadd_ps(pull, _mm256_fmadd_ps(qx, rx, _mm256_mul_ps(qy, ry)), vcos);
                i += 8;
            }
            let sin = hsum256(vsin);
            let cos = hsum256(vcos);
            let norm_sq = sin * sin + cos * cos;
            let (s, c) = if norm_sq > 1e-12 {
                let inv = fast_inv_sqrt(norm_sq);
                (sin * inv, cos * inv)
            } else {
                (0.0, 1.0)
            };
            let vs = _mm256_set1_ps(s);
            let vc = _mm256_set1_ps(c);

            let mut i = 0;
            while i < NODES {
                let qx = _mm256_loadu_ps(ac.rest_qx.as_ptr().add(i));
                let qy = _mm256_loadu_ps(ac.rest_qy.as_ptr().add(i));
                let gx = _mm256_add_ps(vcx_b, _mm256_fmsub_ps(qx, vc, _mm256_mul_ps(qy, vs)));
                let gy = _mm256_add_ps(vcy_b, _mm256_fmadd_ps(qx, vs, _mm256_mul_ps(qy, vc)));
                let cur_x = _mm256_loadu_ps(px.as_ptr().add(i + 1));
                let cur_y = _mm256_loadu_ps(py.as_ptr().add(i + 1));
                let rate = _mm256_loadu_ps(ac.rest_rates.as_ptr().add(i));
                _mm256_storeu_ps(px.as_mut_ptr().add(i + 1), _mm256_fmadd_ps(_mm256_sub_ps(gx, cur_x), rate, cur_x));
                _mm256_storeu_ps(py.as_mut_ptr().add(i + 1), _mm256_fmadd_ps(_mm256_sub_ps(gy, cur_y), rate, cur_y));
                i += 8;
            }

            for i in 0..NODES {
                self.nodes[i].pos = Vec2::new(px[i + 1], py[i + 1]);
            }
            self.com = if !self.has_armor {
                (Vec2::new(cx, cy) * self.shell_mass + self.core.pos * self.core.mass) * self.inv_mass_total
            } else {
                let inv = self.inv_mass_total;
                let mut com = self.core.pos * (self.core.mass * inv);
                for n in &self.nodes {
                    com += n.pos * (n.mass * inv);
                }
                com
            };
            (s, c)
        }
    }

    #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
    fn solve_rest_pose(&mut self, ac: &ActorCache) -> (f32, f32) {
        let mut center = Vec2::ZERO;
        for i in 0..NODES {
            center += self.nodes[i].pos * ac.rest_w[i];
        }
        let (mut sin, mut cos) = (0.0, 0.0);
        for i in 0..NODES {
            let q = Vec2::new(ac.rest_qx[i], ac.rest_qy[i]);
            let r = self.nodes[i].pos - center;
            let p = ac.rest_pull[i];
            sin += p * cross(q, r);
            cos += p * q.dot(r);
        }
        let norm_sq = sin * sin + cos * cos;
        let (s, c) = if norm_sq > 1e-12 {
            let inv = fast_inv_sqrt(norm_sq);
            (sin * inv, cos * inv)
        } else {
            (0.0, 1.0)
        };
        for i in 0..NODES {
            let goal = center + rotate_sc(Vec2::new(ac.rest_qx[i], ac.rest_qy[i]), s, c);
            let n = &mut self.nodes[i];
            n.pos += (goal - n.pos) * ac.rest_rates[i];
        }
        self.com = if !self.has_armor {
            (center * self.shell_mass + self.core.pos * self.core.mass) * self.inv_mass_total
        } else {
            let inv = self.inv_mass_total;
            let mut com = self.core.pos * (self.core.mass * inv);
            for n in &self.nodes {
                com += n.pos * (n.mass * inv);
            }
            com
        };
        (s, c)
    }

    fn solve_tails(&mut self, drive: &Drive, sc: &StepConstants, ac: &ActorCache, angle_s: f32, angle_c: f32) -> bool {
        let steer = if drive.paralysed { 0.0 } else { drive.steer };
        let vigor = ac.tail_vigor;
        let compliance = sc.tail_bend_compliance * if drive.paralysed { 40.0 } else { 1.0 };
        const WP: f32 = 1.0 / TAIL_POINT_MASS;

        let inv_inertia = approx_rcp(self.inertia);
        let com = self.com;
        let curl_r = (HALF_LENGTH * 1.25 * self.stretch.max(1.0) + TAIL_RADIUS) * self.scale + MEMBRANE_SKIN + self.max_padding() + 0.15;
        let curl_r2 = curl_r * curl_r;
        let mut may_curl_body = false;
        let mut total_turn = 0.0;

        for k in 0..self.tails.len() {
            let phase = self.tails[k].phase;
            let segment = ac.tail_seg_base[k] * self.scale;
            let (a, b, t) = ac.tail_mount[k];
            let omt = 1.0 - t;
            let outward = rotate_sc(ac.tail_dir_local[k], angle_s, angle_c);

            let (mut s, mut c) = phase.sin_cos();
            let mut bend_s = [0.0_f32; TAIL_POINTS - 1];
            let mut bend_c = [0.0_f32; TAIL_POINTS - 1];
            for joint in 0..TAIL_POINTS - 1 {
                let along = joint as f32 * (1.0 / (TAIL_POINTS - 2) as f32);
                let envelope = TAIL_ROOT_SWING + (1.0 - TAIL_ROOT_SWING) * along;
                let ang = vigor * TAIL_CURVATURE * envelope * s + steer * TAIL_RUDDER * (1.0 - along);
                let b2 = ang * ang;
                bend_s[joint] = ang * (1.0 - b2 * (1.0 / 6.0 - b2 * (1.0 / 120.0)));
                bend_c[joint] = 1.0 - b2 * (0.5 - b2 * (1.0 / 24.0 - b2 * (1.0 / 720.0)));
                let ns = s * sc.wave_c + c * sc.wave_s;
                c = c * sc.wave_c - s * sc.wave_s;
                s = ns;
            }
            let target0 = rotate_sc(outward, bend_s[0], bend_c[0]);

            let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
            let inv_root_denom = approx_rcp(wa * omt * omt + wb * t * t + WP);
            let mut pa = self.nodes[a].pos;
            let mut pb = self.nodes[b].pos;
            let mut px = [0.0_f32; TAIL_POINTS];
            let mut py = [0.0_f32; TAIL_POINTS];
            for i in 0..TAIL_POINTS {
                px[i] = self.tails[k].points[i].pos.x;
                py[i] = self.tails[k].points[i].pos.y;
            }

            for _ in 0..TAIL_ITERATIONS {
                let first = Vec2::new(px[1] - px[0], py[1] - py[0]);
                let error = fast_clamped_atan2(cross(target0, first), target0.dot(first));
                let inv_f2 = approx_rcp(first.len_sq().max(1e-6));
                let grip = first.perp() * inv_f2;
                let lambda = -error * approx_rcp(2.0 * WP * inv_f2 + inv_inertia + compliance);
                let lwp = lambda * WP;
                px[1] += grip.x * lwp;
                py[1] += grip.y * lwp;
                px[0] -= grip.x * lwp;
                py[0] -= grip.y * lwp;
                total_turn -= lambda * inv_inertia;

                for i in 1..TAIL_POINTS - 1 {
                    let ux = px[i] - px[i - 1];
                    let uy = py[i] - py[i - 1];
                    let vx = px[i + 1] - px[i];
                    let vy = py[i + 1] - py[i];
                    let urx = ux * bend_c[i] - uy * bend_s[i];
                    let ury = ux * bend_s[i] + uy * bend_c[i];
                    let error = fast_clamped_atan2(urx * vy - ury * vx, urx * vx + ury * vy);
                    let inv_u2 = approx_rcp((ux * ux + uy * uy).max(1e-6));
                    let inv_v2 = approx_rcp((vx * vx + vy * vy).max(1e-6));
                    let g_sum = 2.0 * (inv_u2 + inv_v2 + (ux * vx + uy * vy) * inv_u2 * inv_v2);
                    let lwp = -error * approx_rcp(WP * g_sum + compliance) * WP;
                    let lu = inv_u2 * lwp;
                    let lv = inv_v2 * lwp;
                    let dux = -uy * lu;
                    let duy = ux * lu;
                    let dvx = -vy * lv;
                    let dvy = vx * lv;
                    px[i - 1] += dux;
                    py[i - 1] += duy;
                    px[i + 1] += dvx;
                    py[i + 1] += dvy;
                    px[i] -= dux + dvx;
                    py[i] -= duy + dvy;
                }

                let root_x = pa.x * omt + pb.x * t;
                let root_y = pa.y * omt + pb.y * t;
                let pull_x = (root_x - px[0]) * inv_root_denom;
                let pull_y = (root_y - py[0]) * inv_root_denom;
                px[0] += pull_x * WP;
                py[0] += pull_y * WP;
                pa.x -= pull_x * (wa * omt);
                pa.y -= pull_y * (wa * omt);
                pb.x -= pull_x * (wb * t);
                pb.y -= pull_y * (wb * t);

                for i in 0..TAIL_POINTS - 1 {
                    let dx = px[i + 1] - px[i];
                    let dy = py[i + 1] - py[i];
                    let d2 = dx * dx + dy * dy;
                    let factor = if d2 > 1e-12 { 0.5 * (1.0 - segment * fast_inv_sqrt(d2)) } else { 0.5 * (1.0 - segment * 1e6) };
                    let cx = dx * factor;
                    let cy = dy * factor;
                    px[i] += cx;
                    py[i] += cy;
                    px[i + 1] -= cx;
                    py[i + 1] -= cy;
                }
            }

            self.nodes[a].pos = pa;
            self.nodes[b].pos = pb;
            for i in 0..TAIL_POINTS {
                let pt = Vec2::new(px[i], py[i]);
                self.tails[k].points[i].pos = pt;
                if !may_curl_body && i >= 3 && (pt - com).len_sq() < curl_r2 {
                    may_curl_body = true;
                }
            }
        }
        if total_turn != 0.0 {
            let inv = self.inv_mass_total;
            let mut com = self.core.pos * (self.core.mass * inv);
            for n in &self.nodes {
                com += n.pos * (n.mass * inv);
            }
            self.com = com;
            self.turn(total_turn);
        }
        may_curl_body
    }

    fn solve_wall(&mut self, radius: f32) -> bool {
        let safe = radius - self.reach().max(self.tail_reach()) - 0.15;
        if safe > 0.0 && self.com.len_sq() < safe * safe {
            return false;
        }
        let r2 = radius * radius;
        let mut hit = false;
        self.each_node_mut(|n| {
            let l2 = n.pos.len_sq();
            if l2 > r2 {
                n.pos = n.pos * (radius / l2.sqrt());
                hit = true;
            }
        });
        hit
    }

    fn update_velocities(&mut self, sc: &StepConstants) {
        let inv = sc.inv_h;
        let inv_m = self.inv_mass_total;
        self.core.vel = (self.core.pos - self.core.prev) * inv;
        let core_w = self.core.mass * inv_m;
        let mut com = self.core.pos * core_w;
        let mut vel = self.core.vel * core_w;
        for n in &mut self.nodes {
            n.vel = (n.pos - n.prev) * inv;
            let w = n.mass * inv_m;
            com += n.pos * w;
            vel += n.vel * w;
        }
        for t in &mut self.tails {
            for n in &mut t.points {
                n.vel = (n.pos - n.prev) * inv;
            }
        }
        let core_arm = self.core.pos - com;
        let mut inertia = self.core.mass * core_arm.len_sq();
        let mut momentum = self.core.mass * cross(core_arm, self.core.vel - vel);
        let (mut sin, mut cos) = (0.0, 0.0);
        for (n, q) in self.nodes.iter().zip(self.rest) {
            let r = n.pos - com;
            let m = n.mass;
            inertia += m * r.len_sq();
            momentum += m * cross(r, n.vel - vel);
            sin += m * cross(q, r);
            cos += m * q.dot(r);
        }
        self.com = com;
        self.vel = vel;
        self.inertia = inertia;
        let spin = momentum / inertia;
        self.spin = spin;
        self.angle = fast_atan2(sin, cos);

        let settle = sc.cyto_settle;
        for n in &mut self.nodes {
            n.vel += (vel + (n.pos - com).perp() * spin - n.vel) * settle;
        }
        self.core.vel += (vel + core_arm.perp() * spin - self.core.vel) * settle;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SurfacePoint {
    pub edge: usize,
    pub t: f32,
    pub point: Vec2,
    pub normal: Vec2,
    pub distance: f32,
}

impl SurfacePoint {
    pub fn mount(&self) -> f32 {
        crate::world::wrap_angle((self.edge as f32 + self.t) * TAU / NODES as f32)
    }
}

pub fn node_mount(i: usize) -> f32 {
    i as f32 * TAU / NODES as f32
}

fn gouge(marks: &mut [f32; NODES], mount: f32, severity: f32) {
    for (i, m) in marks.iter_mut().enumerate() {
        let away = angle_between(node_mount(i), mount) * NODES as f32 / TAU / WOUND_SPREAD;
        *m = (*m + severity * (-away * away).exp()).min(1.0);
    }
}

fn mark_at(marks: &[f32; NODES], mount: f32) -> f32 {
    let (a, b, t) = mount_nodes(mount);
    marks[a] * (1.0 - t) + marks[b] * t
}

fn expel(p: &mut Vec2, center: Vec2, limit: f32) {
    let gap = *p - center;
    if gap.len_sq() < limit * limit {
        *p = center + gap.normalized() * limit;
    }
}

fn angle_between(a: f32, b: f32) -> f32 {
    crate::world::wrap_angle(a - b).abs()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrikeKind {
    Pierce,
    Blocked,
    Parry { victim_slot: usize },
}

#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub attacker: usize,
    pub victim: usize,
    pub slot: usize,
    pub kind: StrikeKind,
    pub at: Vec2,
    pub mount: f32,
    pub closing_speed: f32,
    pub thrust: f32,
    pub impact_energy: f32,
}

struct Rebound {
    a: usize,
    b: usize,
    at: Vec2,
    normal: Vec2,
    closing: f32,
    restitution: f32,
}

#[inline]
fn record_rebound(best: &mut Option<Rebound>, cand: Rebound) {
    if best.as_ref().is_none_or(|b| cand.closing > b.closing) {
        *best = Some(cand);
    }
}

const MEMBRANE_SKIN: f32 = 0.05;
const MEMBRANE_FRICTION: f32 = 0.35;
const ARMOR_RESTITUTION: f32 = 0.62;
const PARRY_RESTITUTION: f32 = 0.80;
const BLUNT_RESTITUTION: f32 = 0.30;
const FLESH_GRIP: f32 = 9.0;
const FLESH_HOLD: f32 = 45.0;
const STAB_DEPTH: f32 = 0.4;
const RELEASE_SPEED: f32 = 2.5;
pub(crate) const PIERCE_SPEED: f32 = 4.5;
const COMMITMENT: f32 = 1.5;
const STRAND_RELEASE: f32 = 12.0;
const MAX_CACHED_TAILS: usize = 12;

struct StepConstants {
    inv_h: f32,
    scale_alpha: f32,
    edge_compliance: f32,
    area_compliance: f32,
    tail_bend_compliance: f32,
    soft_pull: f32,
    plated_pull: f32,
    cyto_settle: f32,
    air_brake_factor: f32,
    flesh_grip_factor: f32,
    flesh_hold_factor: f32,
    wave_s: f32,
    wave_c: f32,
}

impl StepConstants {
    fn new(h: f32) -> Self {
        let h2 = h * h;
        let (wave_s, wave_c) = (-TAIL_WAVE_STEP).sin_cos();
        Self {
            inv_h: 1.0 / h,
            scale_alpha: (2.2 * h).min(1.0),
            edge_compliance: EDGE_COMPLIANCE / h2,
            area_compliance: AREA_COMPLIANCE / h2,
            tail_bend_compliance: TAIL_BEND_COMPLIANCE / h2,
            soft_pull: 1.0 - (-SHAPE_RATE * SHAPE_RATE * h2).exp(),
            plated_pull: 1.0 - (-ARMOR_SHAPE_RATE * ARMOR_SHAPE_RATE * h2).exp(),
            cyto_settle: 1.0 - (-CYTOPLASM_DAMPING * h).exp(),
            air_brake_factor: (-AIR_BRAKE * h).exp() - 1.0,
            flesh_grip_factor: h * (1.0 - (-FLESH_GRIP * h).exp()),
            flesh_hold_factor: h * (1.0 - (-FLESH_HOLD * h).exp()),
            wave_s,
            wave_c,
        }
    }
}

const MAX_CACHED_RODS: usize = 12;

#[derive(Clone, Copy)]
struct RodSpan {
    root: Vec2,
    tip: Vec2,
    rod: Rod,
}

struct ActorCache {
    scale_moving: bool,
    effort: f32,
    roams: bool,
    throttle: f32,
    paddling: f32,
    wish_dir: Vec2,
    pace: f32,
    edge_inv_denom: [f32; NODES],
    edge_rough: [f32; NODES],
    rest_pull: [f32; NODES],
    rest_w: [f32; NODES],
    rest_rates: [f32; NODES],
    rest_qx: [f32; NODES],
    rest_qy: [f32; NODES],
    tail_count: usize,
    tail_fluid_offset: usize,
    tail_phase_step: f32,
    tail_vigor: f32,
    tail_drag: [(f32, f32); MAX_CACHED_TAILS],
    tail_seg_base: [f32; MAX_CACHED_TAILS],
    tail_mount: [(usize, usize, f32); MAX_CACHED_TAILS],
    tail_dir_local: [Vec2; MAX_CACHED_TAILS],
    rod_count: usize,
    rod_mount: [(usize, usize, f32); MAX_CACHED_RODS],
    rod_dir_local: [Vec2; MAX_CACHED_RODS],
    edge_cell: [(usize, [f32; 4]); NODES],
    edge_flow: [Vec2; NODES],
    edge_push: [Vec2; NODES],
    fluid_sampled: bool,
    wake_push: Vec2,
    wake_offset: Vec2,
}

impl Default for ActorCache {
    fn default() -> Self {
        Self {
            scale_moving: false,
            effort: 0.0,
            roams: false,
            throttle: 0.0,
            paddling: 0.0,
            wish_dir: Vec2::ZERO,
            pace: 0.0,
            edge_inv_denom: [0.0; NODES],
            edge_rough: [1.0; NODES],
            rest_pull: [0.0; NODES],
            rest_w: [0.0; NODES],
            rest_rates: [0.0; NODES],
            rest_qx: [0.0; NODES],
            rest_qy: [0.0; NODES],
            tail_count: 0,
            tail_fluid_offset: 0,
            tail_phase_step: 0.0,
            tail_vigor: 0.0,
            tail_drag: [(0.0, 0.0); MAX_CACHED_TAILS],
            tail_seg_base: [0.0; MAX_CACHED_TAILS],
            tail_mount: [(0, 0, 0.0); MAX_CACHED_TAILS],
            tail_dir_local: [Vec2::ZERO; MAX_CACHED_TAILS],
            rod_count: 0,
            rod_mount: [(0, 0, 0.0); MAX_CACHED_RODS],
            rod_dir_local: [Vec2::ZERO; MAX_CACHED_RODS],
            edge_cell: [(0, [0.0; 4]); NODES],
            edge_flow: [Vec2::ZERO; NODES],
            edge_push: [Vec2::ZERO; NODES],
            fluid_sampled: false,
            wake_push: Vec2::ZERO,
            wake_offset: Vec2::ZERO,
        }
    }
}

impl ActorCache {
    fn init(&mut self, body: &mut SoftBody, drive: &Drive, h: f32, sc: &StepConstants, tail_fluid_offset: usize) {
        if body.rest_dirty || body.stretch != body.cached_stretch || body.wounds != body.cached_wounds {
            body.rebuild_rest();
        }
        self.scale_moving = (body.target_scale - body.scale).abs() > 1e-6;
        self.effort = if drive.paralysed { 0.0 } else { 1.0 };
        self.roams = drive.roams();
        let beat = if self.roams { drive.wish.len() } else { drive.throttle.max(0.0) };
        self.paddling = drive.vigor * if body.tails.is_empty() { TAILLESS_THRUST } else { CILIA_THRUST };
        self.throttle = if self.roams { 0.0 } else { drive.throttle * self.effort };
        self.wish_dir = if self.roams { drive.wish.normalized() } else { Vec2::ZERO };
        self.pace = if self.roams { body.pace(drive) } else { 0.0 };
        let grasp = if self.roams {
            TAIL_SCULL_DRAG
        } else {
            TAIL_AXIAL_DRAG + (TAIL_NORMAL_DRAG - TAIL_AXIAL_DRAG) * drive.throttle.max(0.0)
        };
        let tail_count = body.tails.len().min(MAX_CACHED_TAILS);
        self.tail_count = tail_count;
        self.tail_fluid_offset = tail_fluid_offset;
        let tempo = 1.0 + BUNDLE_TEMPO * body.tails.len().saturating_sub(1) as f32;
        self.tail_phase_step = TAU * h * self.effort * (TAIL_IDLE_HZ + (TAIL_BEAT_HZ * tempo * drive.vigor - TAIL_IDLE_HZ) * beat);
        self.tail_vigor = if drive.paralysed { 0.0 } else { TAIL_IDLE_VIGOR + (1.0 - TAIL_IDLE_VIGOR) * beat };

        for i in 0..NODES {
            let j = (i + 1) % NODES;
            self.edge_inv_denom[i] = 1.0 / (body.inv_mass[i] + body.inv_mass[j] + sc.edge_compliance);
            self.edge_rough[i] = if body.armored[i] && body.armored[j] { ARMOR_ROUGHNESS } else { 1.0 };
        }

        let inv_stretch = 1.0 / body.stretch;
        let drag_base = drive.vigor * drive.viscosity * TAIL_SEGMENT * h / TAIL_POINT_MASS;

        for (k, tail) in body.tails.iter().enumerate().take(tail_count) {
            let grip = tail.power() * drag_base;
            self.tail_drag[k] = (1.0 - (-TAIL_AXIAL_DRAG * grip).exp(), 1.0 - (-grasp * grip).exp());
            self.tail_seg_base[k] = TAIL_SEGMENT * (1.0 + (tail.level as f32 - 1.0) * 0.07);
            self.tail_mount[k] = mount_nodes(tail.mount);
            let out = rest_normal(tail.mount);
            let astern = crate::world::wrap_angle(PI - out.angle());
            let swept = rotate(out, astern.clamp(-TAIL_SWEEP, TAIL_SWEEP));
            self.tail_dir_local[k] = Vec2::new(swept.x * inv_stretch, swept.y * body.stretch).normalized();
        }

        let rod_count = body.rods.len().min(MAX_CACHED_RODS);
        self.rod_count = rod_count;
        for (k, rod) in body.rods.iter().enumerate().take(rod_count) {
            self.rod_mount[k] = mount_nodes(rod.mount);
            self.rod_dir_local[k] = Vec2::new(rod.normal.x * inv_stretch, rod.normal.y * body.stretch).normalized();
        }

        self.fluid_sampled = false;
        self.wake_push = Vec2::ZERO;
        self.wake_offset = Vec2::ZERO;
        self.refresh_rest(body, sc);
    }

    fn refresh_rest(&mut self, body: &SoftBody, sc: &StepConstants) {
        let mut total = 0.0;
        for i in 0..NODES {
            let r = if body.armored[i] { sc.plated_pull } else { sc.soft_pull };
            self.rest_rates[i] = r;
            let p = body.nodes[i].mass * r;
            self.rest_pull[i] = p;
            total += p;
        }
        let inv_total = 1.0 / total;
        let mut rest_center = Vec2::ZERO;
        for i in 0..NODES {
            let w = self.rest_pull[i] * inv_total;
            self.rest_w[i] = w;
            rest_center += body.rest[i] * w;
        }
        for i in 0..NODES {
            let q = body.rest[i] - rest_center;
            self.rest_qx[i] = q.x;
            self.rest_qy[i] = q.y;
        }
    }

    fn flush_cached_pushes(
        &mut self,
        fluid: &mut FluidGrid,
        tail_cell: &[[(usize, [f32; 4]); TAIL_POINTS]],
        tail_push: &mut [[Vec2; TAIL_POINTS]],
    ) {
        if !self.fluid_sampled || fluid.calm_water {
            return;
        }
        for i in 0..NODES {
            let (ci, cw) = self.edge_cell[i];
            fluid.push_at(ci, cw, self.edge_push[i]);
            self.edge_push[i] = Vec2::ZERO;
        }
        let base = self.tail_fluid_offset;
        for k in 0..self.tail_count {
            for i in 1..TAIL_POINTS {
                let (ci, cw) = tail_cell[base + k][i];
                fluid.push_at(ci, cw, tail_push[base + k][i]);
                tail_push[base + k][i] = Vec2::ZERO;
            }
        }
    }

    fn sample_fluid(
        &mut self,
        body: &SoftBody,
        fluid: &FluidGrid,
        tail_cell: &mut [[(usize, [f32; 4]); TAIL_POINTS]],
        tail_flow: &mut [[Vec2; TAIL_POINTS]],
        tail_push: &mut [[Vec2; TAIL_POINTS]],
    ) {
        if fluid.calm_water {
            return;
        }
        for i in 0..NODES {
            let j = (i + 1) % NODES;
            let mid = (body.nodes[i].pos + body.nodes[j].pos) * 0.5;
            let (ci, cw) = fluid.locate_weights(mid);
            self.edge_cell[i] = (ci, cw);
            self.edge_flow[i] = fluid.sample_at(ci, cw);
            self.edge_push[i] = Vec2::ZERO;
        }
        let base = self.tail_fluid_offset;
        for k in 0..self.tail_count {
            let pts = &body.tails[k].points;
            for i in 1..TAIL_POINTS {
                let (ci, cw) = fluid.locate_weights(pts[i].pos);
                tail_cell[base + k][i] = (ci, cw);
                tail_flow[base + k][i] = fluid.sample_at(ci, cw);
                tail_push[base + k][i] = Vec2::ZERO;
            }
        }
        self.fluid_sampled = true;
    }

    fn flush_fluid(
        &mut self,
        com: Vec2,
        fluid: &mut FluidGrid,
        tail_cell: &[[(usize, [f32; 4]); TAIL_POINTS]],
        tail_push: &mut [[Vec2; TAIL_POINTS]],
    ) {
        if fluid.calm_water {
            return;
        }
        self.flush_cached_pushes(fluid, tail_cell, tail_push);
        if self.wake_push != Vec2::ZERO {
            fluid.push(com + self.wake_offset, self.wake_push);
            self.wake_push = Vec2::ZERO;
        }
    }
}

struct StepScratch {
    caches: Vec<ActorCache>,
    tail_cell: Vec<[(usize, [f32; 4]); TAIL_POINTS]>,
    tail_flow: Vec<[Vec2; TAIL_POINTS]>,
    tail_push: Vec<[Vec2; TAIL_POINTS]>,
    rebounds: Vec<Rebound>,
    reaches: Vec<f32>,
    tail_reaches: Vec<f32>,
    body_aabbs: Vec<Aabb>,
    tails_aabbs: Vec<Aabb>,
    rods_aabbs: Vec<Option<Aabb>>,
    rod_spans: Vec<[RodSpan; MAX_CACHED_RODS]>,
    near_pairs: Vec<(usize, usize, f32)>,
    has_near: Vec<bool>,
}

impl StepScratch {
    fn new() -> Self {
        Self {
            caches: Vec::new(),
            tail_cell: Vec::new(),
            tail_flow: Vec::new(),
            tail_push: Vec::new(),
            rebounds: Vec::new(),
            reaches: Vec::new(),
            tail_reaches: Vec::new(),
            body_aabbs: Vec::new(),
            tails_aabbs: Vec::new(),
            rods_aabbs: Vec::new(),
            rod_spans: Vec::new(),
            near_pairs: Vec::new(),
            has_near: Vec::new(),
        }
    }
}

std::thread_local! {
    static STEP_SCRATCH: core::cell::RefCell<StepScratch> = core::cell::RefCell::new(StepScratch::new());
}

fn fill_rod_spans(body: &SoftBody, ac: &ActorCache, out: &mut [RodSpan; MAX_CACHED_RODS]) -> Option<Aabb> {
    if ac.rod_count == 0 {
        return None;
    }
    let (s, c) = body.angle.sin_cos();
    let scale = body.scale;
    let mut aabb = Aabb { min_x: f32::INFINITY, max_x: f32::NEG_INFINITY, min_y: f32::INFINITY, max_y: f32::NEG_INFINITY };
    for k in 0..ac.rod_count {
        let rod = body.rods[k];
        let (a, b, t) = ac.rod_mount[k];
        let root = body.nodes[a].pos * (1.0 - t) + body.nodes[b].pos * t;
        let tip = root + rotate_sc(ac.rod_dir_local[k], s, c) * (rod.length * scale);
        out[k] = RodSpan { root, tip, rod };
        let r = rod.radius * scale;
        aabb.min_x = aabb.min_x.min(root.x.min(tip.x) - r);
        aabb.max_x = aabb.max_x.max(root.x.max(tip.x) + r);
        aabb.min_y = aabb.min_y.min(root.y.min(tip.y) - r);
        aabb.max_y = aabb.max_y.max(root.y.max(tip.y) + r);
    }
    Some(aabb)
}

pub struct Actor<'a> {
    pub index: usize,
    pub y: f32,
    pub drive: Drive,
    pub body: &'a mut SoftBody,
}

pub fn step_actors(actors: &mut [Actor], fluid: &mut FluidGrid, arena_radius: f32, dt: f32) -> Vec<Strike> {
    if !actors.is_empty() && arena_radius < 44.0 {
        fluid.constrain_radius(arena_radius + 6.0);
    }
    let steps = (dt / SUBSTEP).round().max(1.0) as usize;
    let h = dt / steps as f32;
    let sc = StepConstants::new(h);
    let mut strikes = Vec::new();
    let n = actors.len();

    STEP_SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        if scratch.caches.len() < n {
            scratch.caches.resize_with(n, ActorCache::default);
        }
        let mut total_tails = 0usize;
        for (idx, a) in actors.iter_mut().enumerate() {
            scratch.caches[idx].init(a.body, &a.drive, h, &sc, total_tails);
            total_tails += scratch.caches[idx].tail_count;
        }
        if scratch.tail_cell.len() < total_tails {
            scratch.tail_cell.resize(total_tails, [(0, [0.0; 4]); TAIL_POINTS]);
            scratch.tail_flow.resize(total_tails, [Vec2::ZERO; TAIL_POINTS]);
            scratch.tail_push.resize(total_tails, [Vec2::ZERO; TAIL_POINTS]);
        }
        let empty_aabb = Aabb { min_x: 0.0, max_x: 0.0, min_y: 0.0, max_y: 0.0 };
        let empty_span = RodSpan { root: Vec2::ZERO, tip: Vec2::ZERO, rod: Rod { slot: 0, mount: 0.0, normal: Vec2::ZERO, length: 0.0, radius: 0.0, sharp: false, pierces_at: 0.0 } };
        scratch.reaches.resize(n, 0.0);
        scratch.tail_reaches.resize(n, 0.0);
        scratch.body_aabbs.resize(n, empty_aabb);
        scratch.tails_aabbs.resize(n, empty_aabb);
        scratch.rods_aabbs.resize(n, None);
        scratch.rod_spans.resize(n, [empty_span; MAX_CACHED_RODS]);
        scratch.has_near.resize(n, false);

        let StepScratch {
            caches,
            tail_cell,
            tail_flow,
            tail_push,
            rebounds,
            reaches,
            tail_reaches,
            body_aabbs,
            tails_aabbs,
            rods_aabbs,
            rod_spans,
            near_pairs,
            has_near,
        } = &mut *scratch;

        for (idx, a) in actors.iter().enumerate() {
            reaches[idx] = a.body.reach();
            tail_reaches[idx] = a.body.tail_reach();
        }

        for step_i in 0..steps {
            let resample_fluid = !fluid.calm_water && (step_i & 3) == 0;
            for (idx, a) in actors.iter_mut().enumerate() {
                let ac = &mut caches[idx];
                if resample_fluid {
                    if step_i > 0 {
                        ac.flush_cached_pushes(fluid, tail_cell, tail_push);
                    }
                    ac.sample_fluid(a.body, fluid, tail_cell, tail_flow, tail_push);
                }
                a.body.apply_forces(&a.drive, fluid, h, &sc, ac, tail_flow, tail_push);
                a.body.integrate(h);
                let may_curl_body = a.body.solve_shape(&a.drive, &sc, ac);
                if may_curl_body || a.body.tails.len() > 1 {
                    curl(a.body, h, may_curl_body);
                }
                let hit_wall = a.body.solve_wall(arena_radius);
                if hit_wall {
                    a.body.measure();
                }
                if ac.scale_moving {
                    reaches[idx] = a.body.reach();
                    tail_reaches[idx] = a.body.tail_reach();
                }
            }
            rebounds.clear();
            if n > 1 {
                near_pairs.clear();
                has_near.fill(false);
                for i in 0..n {
                    let yi = actors[i].y;
                    let ci = actors[i].body.com;
                    let ri = reaches[i].max(tail_reaches[i]);
                    for j in i + 1..n {
                        if (yi - actors[j].y).abs() > 4.5 {
                            continue;
                        }
                        let max_span = ri + reaches[j].max(tail_reaches[j]);
                        let dist_sq = (ci - actors[j].body.com).len_sq();
                        if dist_sq < max_span * max_span || actors[i].body.trampled || actors[j].body.trampled {
                            near_pairs.push((i, j, dist_sq));
                            has_near[i] = true;
                            has_near[j] = true;
                        }
                    }
                }
                if !near_pairs.is_empty() {
                    for idx in 0..n {
                        if !has_near[idx] {
                            continue;
                        }
                        if !actors[idx].body.tails.is_empty() {
                            actors[idx].body.measure();
                        }
                        let body = &actors[idx].body;
                        body_aabbs[idx] = Aabb::of_nodes(&body.nodes);
                        rods_aabbs[idx] = fill_rod_spans(body, &caches[idx], &mut rod_spans[idx]);
                        if !body.tails.is_empty() {
                            let mut ta = Aabb::of_points(&body.tails[0].points[1..]);
                            for t in &body.tails[1..] {
                                ta.merge(Aabb::of_points(&t.points[1..]));
                            }
                            tails_aabbs[idx] = ta;
                        }
                    }
                    for &(i, j, dist_sq) in near_pairs.iter() {
                        let (left, right) = actors.split_at_mut(j);
                        let (a, b) = (&mut left[i], &mut right[0]);
                        let body_span = reaches[i] + reaches[j];
                        if dist_sq < body_span * body_span {
                            let mut best_rebound = None;
                            let mut moved = false;
                            if let (Some(ra), Some(rb)) = (rods_aabbs[i], rods_aabbs[j]) {
                                if ra.overlaps_padded(&rb, 0.0) {
                                    if clash_rods_cached(a, b, &rod_spans[i][..caches[i].rod_count], &rod_spans[j][..caches[j].rod_count], (i, j), h, &mut best_rebound, &mut strikes) {
                                        moved = true;
                                    }
                                }
                            }
                            if let Some(ra) = rods_aabbs[i] {
                                if ra.overlaps_padded(&body_aabbs[j], b.body.max_padding() + 0.02) {
                                    let spans_i = if moved {
                                        rods_aabbs[i] = fill_rod_spans(a.body, &caches[i], &mut rod_spans[i]);
                                        &rod_spans[i][..caches[i].rod_count]
                                    } else {
                                        &rod_spans[i][..caches[i].rod_count]
                                    };
                                    if strike_cached(a, b, spans_i, (i, j), h, &sc, &mut best_rebound, &mut strikes) {
                                        moved = true;
                                    }
                                }
                            }
                            if let Some(rb) = rods_aabbs[j] {
                                if rb.overlaps_padded(&body_aabbs[i], a.body.max_padding() + 0.02) {
                                    let spans_j = if moved {
                                        rods_aabbs[j] = fill_rod_spans(b.body, &caches[j], &mut rod_spans[j]);
                                        &rod_spans[j][..caches[j].rod_count]
                                    } else {
                                        &rod_spans[j][..caches[j].rod_count]
                                    };
                                    if strike_cached(b, a, spans_j, (j, i), h, &sc, &mut best_rebound, &mut strikes) {
                                        moved = true;
                                    }
                                }
                            }
                            if moved {
                                body_aabbs[i] = Aabb::of_nodes(&a.body.nodes);
                                body_aabbs[j] = Aabb::of_nodes(&b.body.nodes);
                            }
                            let pad = MEMBRANE_SKIN + a.body.max_padding() + b.body.max_padding();
                            if body_aabbs[i].overlaps_padded(&body_aabbs[j], pad) {
                                press(a.body, b.body, &mut body_aabbs[j], (i, j), h, &mut best_rebound);
                                body_aabbs[i] = Aabb::of_nodes(&a.body.nodes);
                                press(b.body, a.body, &mut body_aabbs[i], (j, i), h, &mut best_rebound);
                                body_aabbs[j] = Aabb::of_nodes(&b.body.nodes);
                            }
                            if let Some(r) = best_rebound {
                                rebounds.push(r);
                            }
                        }
                        let tail_a = tail_reaches[i];
                        let tail_b = tail_reaches[j];
                        if tail_a > 0.0 {
                            let pad_ab = MEMBRANE_SKIN + TAIL_RADIUS * a.body.scale + b.body.max_padding();
                            if tails_aabbs[i].overlaps_padded(&body_aabbs[j], pad_ab) || a.body.trampled {
                                drape(a.body, b.body, &mut body_aabbs[j], h);
                            }
                            if tail_b > 0.0 && tails_aabbs[i].overlaps_padded(&tails_aabbs[j], TAIL_RADIUS * (a.body.scale + b.body.scale)) {
                                tangle(a.body, b.body);
                            }
                        }
                        if tail_b > 0.0 {
                            let pad_ba = MEMBRANE_SKIN + TAIL_RADIUS * b.body.scale + a.body.max_padding();
                            if tails_aabbs[j].overlaps_padded(&body_aabbs[i], pad_ba) || b.body.trampled {
                                drape(b.body, a.body, &mut body_aabbs[i], h);
                            }
                        }
                    }
                }
            }
            for a in actors.iter_mut() {
                a.body.update_velocities(&sc);
            }
            for r in rebounds.drain(..) {
                let relative = actors[r.a].body.point_velocity(r.at) - actors[r.b].body.point_velocity(r.at);
                let missing = r.closing.max(0.0) * r.restitution + relative.dot(r.normal);
                if missing <= 0.0 {
                    continue;
                }
                let share = actors[r.a].body.inverse_mass_at(r.at, r.normal) + actors[r.b].body.inverse_mass_at(r.at, r.normal);
                let impulse = r.normal * (-missing / share);
                actors[r.a].body.apply_impulse(r.at, impulse);
                actors[r.b].body.apply_impulse(r.at, -impulse);
            }
            if caches[..n].iter().any(|c| c.scale_moving) {
                for (c, a) in caches[..n].iter_mut().zip(actors.iter()) {
                    if c.scale_moving {
                        c.scale_moving = (a.body.target_scale - a.body.scale).abs() > 1e-6;
                    }
                }
            }
        }
        for (c, a) in caches[..n].iter_mut().zip(actors.iter()) {
            c.flush_fluid(a.body.com, fluid, tail_cell, tail_push);
        }
    });
    strikes
}

fn separate(a: &mut SoftBody, b: &mut SoftBody, at: Vec2, normal: Vec2, depth: f32) {
    let push = normal * (depth / (a.inverse_mass_at(at, normal) + b.inverse_mass_at(at, normal)));
    a.displace(at, -push);
    b.displace(at, push);
}

fn impact(a: &SoftBody, b: &SoftBody, at: Vec2, normal: Vec2) -> (f32, f32) {
    let closing = (a.point_velocity(at) - b.point_velocity(at)).dot(normal);
    let effective_mass = 1.0 / (a.inverse_mass_at(at, normal) + b.inverse_mass_at(at, normal));
    (closing, 0.5 * effective_mass * closing.max(0.0).powi(2))
}

fn stab_speed(wielder: &SoftBody, target: &SoftBody, at: Vec2, blade: Vec2) -> f32 {
    let along = blade.normalized();
    let own = wielder.vel.dot(along);
    (own - target.point_velocity(at).dot(along)).min(own * COMMITMENT).max(0.0)
}

fn release_depth(closing: f32, h: f32) -> f32 {
    (closing + RELEASE_SPEED).max(0.0) * h
}

fn clash_rods_cached(
    a: &mut Actor,
    b: &mut Actor,
    spans_a: &[RodSpan],
    spans_b: &[RodSpan],
    pair: (usize, usize),
    h: f32,
    best_rebound: &mut Option<Rebound>,
    strikes: &mut Vec<Strike>,
) -> bool {
    let mut moved = false;
    for sa in spans_a {
        let wa = sa.rod;
        let (a0, a1) = (sa.root, sa.tip);
        for sb in spans_b {
            let wb = sb.rod;
            let (b0, b1) = (sb.root, sb.tip);
            let limit = wa.radius * a.body.scale + wb.radius * b.body.scale;
            if a0.x.max(a1.x) + limit < b0.x.min(b1.x)
                || a0.x.min(a1.x) - limit > b0.x.max(b1.x)
                || a0.y.max(a1.y) + limit < b0.y.min(b1.y)
                || a0.y.min(a1.y) - limit > b0.y.max(b1.y)
            {
                continue;
            }
            let (pa, pb) = closest_between(a0, a1, b0, b1);
            let gap = pb - pa;
            let dist_sq = gap.len_sq();
            if dist_sq >= limit * limit {
                continue;
            }
            let distance = dist_sq.sqrt();
            let normal = if distance > 0.02 { gap * (1.0 / distance) } else { (b0 - a0).normalized() };
            let at = (pa + pb) * 0.5;
            let (stab_a, stab_b) = (stab_speed(a.body, b.body, at, a1 - a0), stab_speed(b.body, a.body, at, b1 - b0));
            if wa.sharp && wb.sharp && (stab_a >= PIERCE_SPEED) != (stab_b >= PIERCE_SPEED) {
                continue;
            }
            let (closing, energy) = impact(a.body, b.body, at, normal);
            separate(a.body, b.body, at, normal, (limit - distance).min(release_depth(closing, h)));
            moved = true;
            let crossed = wa.sharp && wb.sharp && stab_a.min(stab_b) >= PIERCE_SPEED;
            let restitution = if crossed { PARRY_RESTITUTION } else { BLUNT_RESTITUTION };
            record_rebound(best_rebound, Rebound { a: pair.0, b: pair.1, at, normal, closing, restitution });
            let (attacker, victim, slot, mount, kind) = match (wa.sharp, wb.sharp) {
                (true, true) => (a.index, b.index, wa.slot, wb.mount, StrikeKind::Parry { victim_slot: wb.slot }),
                (true, false) => (a.index, b.index, wa.slot, wb.mount, StrikeKind::Pierce),
                (false, true) => (b.index, a.index, wb.slot, wa.mount, StrikeKind::Pierce),
                (false, false) => continue,
            };
            let thrust = match kind {
                StrikeKind::Parry { .. } => stab_a.min(stab_b),
                _ if wa.sharp => stab_a,
                _ => stab_b,
            };
            strikes.push(Strike { attacker, victim, slot, kind, at, mount, closing_speed: closing.max(0.0), thrust, impact_energy: energy });
        }
    }
    moved
}

fn strike_cached(
    a: &mut Actor,
    b: &mut Actor,
    spans_a: &[RodSpan],
    pair: (usize, usize),
    h: f32,
    sc: &StepConstants,
    best_rebound: &mut Option<Rebound>,
    strikes: &mut Vec<Strike>,
) -> bool {
    let mut moved = false;
    for sa in spans_a {
        let w = sa.rod;
        let (root, tip) = (sa.root, sa.tip);
        let Some(entry) = b.body.entry(root, tip) else {
            continue;
        };
        let inward = -entry.normal;
        let blocked = b.body.plated_at(entry.mount());
        let (closing, energy) = impact(a.body, b.body, entry.point, inward);
        let thrust = stab_speed(a.body, b.body, entry.point, tip - root);
        let piercing = w.sharp && thrust >= w.pierces_at;
        moved = true;
        if blocked || !piercing {
            let depth = (tip - entry.point).dot(inward).min(release_depth(closing, h));
            separate(a.body, b.body, entry.point, inward, depth);
            let restitution = if piercing { ARMOR_RESTITUTION } else { BLUNT_RESTITUTION };
            record_rebound(best_rebound, Rebound { a: pair.0, b: pair.1, at: entry.point, normal: inward, closing, restitution });
            if !piercing {
                continue;
            }
        } else {
            let along = (tip - root).normalized();
            let slip = a.body.point_velocity(entry.point) - b.body.point_velocity(entry.point);
            separate(a.body, b.body, entry.point, along, slip.dot(along) * sc.flesh_grip_factor);
            let perp = along.perp();
            separate(a.body, b.body, entry.point, perp, slip.dot(perp) * sc.flesh_hold_factor);
            let excess = (entry.distance - STAB_DEPTH * w.length * a.body.scale).min(release_depth(slip.dot(along), h));
            if excess > 0.0 {
                let share = a.body.inverse_mass_at(entry.point, along) + b.body.edge_softness(&entry);
                let push = along * (excess / share);
                a.body.displace(entry.point, -push);
                b.body.push_edge(&entry, entry.point, push);
            }
        }
        strikes.push(Strike {
            attacker: a.index,
            victim: b.index,
            slot: w.slot,
            kind: if blocked { StrikeKind::Blocked } else { StrikeKind::Pierce },
            at: entry.point,
            mount: entry.mount(),
            closing_speed: closing.max(0.0),
            thrust,
            impact_energy: energy,
        });
    }
    moved
}

struct Touch {
    surface: SurfacePoint,
    normal: Vec2,
    push: Vec2,
    closing: f32,
}

fn touch(n: &mut Node, padding: f32, b: &mut SoftBody, b_aabb: &mut Aabb, rigid_closing: impl Fn(&SoftBody, Vec2, Vec2) -> f32, h: f32) -> Option<Touch> {
    let p = n.pos;
    let max_pad = MEMBRANE_SKIN + padding + b.max_padding();
    if !b_aabb.contains_padded(p, max_pad) {
        return None;
    }
    let inside = b_aabb.contains_padded(p, 0.0) && b.contains(p);
    let mut best_edge = 0;
    let mut best_t = 0.0;
    let mut best_point = b.nodes[0].pos;
    let mut best_d2 = f32::INFINITY;
    for i in 0..NODES {
        let a = b.nodes[i].pos;
        let next = b.nodes[(i + 1) % NODES].pos;
        let ab = next - a;
        let t = ((p - a).dot(ab) / ab.len_sq().max(1e-9)).max(0.0).min(1.0);
        let pt = a + ab * t;
        let d2 = (p - pt).len_sq();
        if d2 < best_d2 {
            best_d2 = d2;
            best_edge = i;
            best_t = t;
            best_point = pt;
        }
    }
    if !inside && best_d2 >= max_pad * max_pad {
        return None;
    }
    let dist = best_d2.sqrt();
    let side = if inside { -1.0 } else { 1.0 };
    let pad_b = b.padding_at(best_edge) * (1.0 - best_t) + b.padding_at((best_edge + 1) % NODES) * best_t;
    let depth = MEMBRANE_SKIN + padding + pad_b - side * dist;
    if depth <= 0.0 {
        return None;
    }
    let (j, k, t) = (best_edge, (best_edge + 1) % NODES, best_t);
    let surface_normal = -(b.nodes[k].pos - b.nodes[j].pos).perp().normalized();
    let surface = SurfacePoint { edge: best_edge, t: best_t, point: best_point, normal: surface_normal, distance: dist };
    let wi = 1.0 / n.mass;
    let share = wi + b.edge_softness(&surface);
    let apart = (p - best_point) * side;
    let normal = if dist > 1e-4 { apart * (1.0 / dist) } else { surface_normal };
    let closing = rigid_closing(b, best_point, normal);
    let slam = (b.nodes[j].vel - n.vel).dot(normal).max(closing);
    let depth = depth.min(release_depth(slam, h));

    let moved = |n: &Node| n.pos - n.prev;
    let slide = moved(n) - moved(&b.nodes[j]) * (1.0 - t) - moved(&b.nodes[k]) * t;
    let tangent = normal.perp();
    let drag = slide.dot(tangent).clamp(-MEMBRANE_FRICTION * depth, MEMBRANE_FRICTION * depth);
    let push = (normal * depth - tangent * drag) * (1.0 / share);
    n.pos += push * wi;
    b.push_edge(&surface, p, -push);
    *b_aabb = Aabb::of_nodes(&b.nodes);
    Some(Touch { surface, normal, push, closing })
}

fn press(a: &mut SoftBody, b: &mut SoftBody, b_aabb: &mut Aabb, pair: (usize, usize), h: f32, best_rebound: &mut Option<Rebound>) {
    for i in 0..NODES {
        let mut node = a.nodes[i];
        let Some(t) = touch(&mut node, a.padding_at(i), b, b_aabb, |b, at, normal| impact(a, b, at, -normal).0, h) else {
            continue;
        };
        a.nodes[i] = node;
        a.com += t.push * a.inv_mass_total;
        if a.armored[i] || b.armored[t.surface.edge] {
            record_rebound(
                best_rebound,
                Rebound {
                    a: pair.0,
                    b: pair.1,
                    at: t.surface.point,
                    normal: -t.normal,
                    closing: t.closing,
                    restitution: ARMOR_RESTITUTION,
                },
            );
        }
    }
}

fn drape(a: &mut SoftBody, b: &mut SoftBody, b_aabb: &mut Aabb, h: f32) {
    let tail_pad = TAIL_RADIUS * a.scale;
    let max_pad = MEMBRANE_SKIN + tail_pad + b.max_padding();
    let charged = (b.vel - a.vel).dot((a.com - b.com).normalized()) > TRAMPLE_SPEED;
    let mut under = false;
    for t in &mut a.tails {
        if !charged && !Aabb::of_points(&t.points[1..]).overlaps_padded(b_aabb, max_pad) {
            continue;
        }
        for n in &mut t.points[1..] {
            if charged || a.trampled && b_aabb.contains_padded(n.pos, 0.0) && b.contains(n.pos) && b.nearest_surface(n.pos).distance > TRAMPLED_DEPTH {
                under = true;
            } else {
                touch(n, tail_pad, b, b_aabb, |_, _, _| STRAND_RELEASE, h);
            }
        }
    }
    a.trampled = under;
}

fn curl(body: &mut SoftBody, h: f32, check_body: bool) {
    let mut tails = core::mem::take(&mut body.tails);
    if check_body {
        let mut aabb = Aabb::of_nodes(&body.nodes);
        let tail_pad = TAIL_RADIUS * body.scale;
        let max_pad = MEMBRANE_SKIN + tail_pad + body.max_padding();
        for t in &mut tails {
            if Aabb::of_points(&t.points[3..]).overlaps_padded(&aabb, max_pad) {
                for n in &mut t.points[3..] {
                    touch(n, tail_pad, body, &mut aabb, |_, _, _| STRAND_RELEASE, h);
                }
            }
        }
    }
    let self_limit = TAIL_RADIUS * 2.0 * body.scale;
    for i in 1..tails.len() {
        let (left, right) = tails.split_at_mut(i);
        let ra = Aabb::of_points(&right[0].points[2..]);
        for t in left.iter_mut() {
            if Aabb::of_points(&t.points[2..]).overlaps_padded(&ra, self_limit) {
                repel(&mut t.points[2..], &mut right[0].points[2..], self_limit);
            }
        }
    }
    body.tails = tails;
}

fn tangle(a: &mut SoftBody, b: &mut SoftBody) {
    if a.tails.is_empty() || b.tails.is_empty() {
        return;
    }
    let limit = TAIL_RADIUS * (a.scale + b.scale);
    let mut b_aabbs = [Aabb { min_x: 0.0, max_x: 0.0, min_y: 0.0, max_y: 0.0 }; MAX_CACHED_TAILS];
    let nb = b.tails.len().min(MAX_CACHED_TAILS);
    let mut b_all = Aabb::of_points(&b.tails[0].points[1..]);
    b_aabbs[0] = b_all;
    for k in 1..nb {
        let ab = Aabb::of_points(&b.tails[k].points[1..]);
        b_aabbs[k] = ab;
        b_all.merge(ab);
    }
    for ta in &mut a.tails {
        let aa = Aabb::of_points(&ta.points[1..]);
        if !aa.overlaps_padded(&b_all, limit) {
            continue;
        }
        for (k, tb) in b.tails.iter_mut().enumerate() {
            if k >= nb || aa.overlaps_padded(&b_aabbs[k], limit) {
                repel(&mut ta.points[1..], &mut tb.points[1..], limit);
            }
        }
    }
}

fn repel(left: &mut [Node], right: &mut [Node], limit: f32) {
    let limit_sq = limit * limit;
    for p in left {
        for q in right.iter_mut() {
            let gap = q.pos - p.pos;
            let d2 = gap.len_sq();
            if d2 < limit_sq && d2 > 1e-8 {
                let distance = d2.sqrt();
                let push = gap * ((limit - distance) * 0.5 / distance);
                p.pos += -push;
                q.pos += push;
            }
        }
    }
}

pub(crate) fn span(body: &SoftBody, w: &Rod) -> (Vec2, Vec2) {
    let root = body.mount_point(w.mount);
    (root, root + body.lean(w.normal) * (w.length * body.scale))
}

fn closest_between(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> (Vec2, Vec2) {
    let on = |p: Vec2, s: Vec2, e: Vec2| {
        let d = e - s;
        s + d * ((p - s).dot(d) / d.len_sq().max(1e-9)).clamp(0.0, 1.0)
    };
    let (da, db) = (a1 - a0, b1 - b0);
    let denominator = cross(da, db);
    if denominator.abs() > 1e-6 {
        let s = cross(b0 - a0, db) / denominator;
        let u = cross(b0 - a0, da) / denominator;
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&u) {
            let p = a0 + da * s;
            return (p, p);
        }
    }
    [(a0, on(a0, b0, b1)), (a1, on(a1, b0, b1)), (on(b0, a0, a1), b0), (on(b1, a0, a1), b1)]
        .into_iter()
        .min_by(|x, y| (x.0 - x.1).len_sq().total_cmp(&(y.0 - y.1).len_sq()))
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn organs(list: &[(OrganKind, f32)]) -> Vec<OrganSlot> {
        list.iter().map(|&(k, a)| OrganSlot::new(k, 1, a)).collect()
    }

    fn body(pos: Vec2, heading: f32, vel: Vec2, organs: &[OrganSlot]) -> SoftBody {
        let mut body = SoftBody::new(pos, heading, 1.29, 1.15, organs);
        body.align(pos, vel, heading, 0.0);
        body
    }

    fn drift(bodies: &mut [SoftBody], seconds: f32, mut watch: impl FnMut(&[SoftBody])) {
        let drive = Drive { paralysed: true, ..Drive::default() };
        let mut water = FluidGrid::new(72.0);
        for _ in 0..(seconds * 60.0) as usize {
            let mut actors: Vec<Actor> =
                bodies.iter_mut().enumerate().map(|(index, body)| Actor { index, y: 0.0, drive, body }).collect();
            step_actors(&mut actors, &mut water, 1000.0, 1.0 / 60.0);
            watch(bodies);
        }
    }

    fn total(bodies: &[SoftBody]) -> (Vec2, f32, f32) {
        bodies.iter().fold((Vec2::ZERO, 0.0, 0.0), |(p, l, e), b| {
            (p + b.momentum(), l + b.angular_momentum(), e + b.kinetic_energy())
        })
    }

    #[test]
    fn collisions_conserve_linear_and_angular_momentum_for_random_hits() {
        let mut rng = Rng::new(91);
        for case in 0..60 {
            let kinds = [OrganKind::Spike, OrganKind::Armor, OrganKind::Flagellum, OrganKind::Toxin];
            let mut build = || {
                organs(&[
                    (kinds[rng.usize(4)], rng.range(-PI, PI)),
                    (kinds[rng.usize(4)], rng.range(-PI, PI)),
                    (OrganKind::Flagellum, PI),
                ])
            };
            let (oa, ob) = (build(), build());
            let offset = rng.range(-1.2, 1.2);
            let mut bodies = [
                body(Vec2::new(-4.0, offset), rng.range(-PI, PI), Vec2::new(9.0, 0.0), &oa),
                body(Vec2::new(4.0, 0.0), rng.range(-PI, PI), Vec2::new(-7.0, 1.0), &ob),
            ];
            let (p0, l0, e0) = total(&bodies);
            drift(&mut bodies, 1.5, |_| {});
            let (p1, l1, e1) = total(&bodies);
            assert!((p1 - p0).len() < 0.1, "case {case}: momentum {p0:?} -> {p1:?}");
            assert!((l1 - l0).abs() < 1.5, "case {case}: angular momentum {l0} -> {l1}");
            assert!(e1 < e0, "case {case}: energy grew {e0} -> {e1}");
            assert!((bodies[0].com - bodies[1].com).len() > 1.0, "case {case}: bodies merged");
        }
    }

    #[test]
    fn nothing_that_belongs_to_one_cell_ends_up_inside_another() {
        let all = [OrganKind::Jet, OrganKind::Toxin, OrganKind::Shock, OrganKind::Sucker, OrganKind::Armor, OrganKind::Flagellum];
        for (kind, speed) in all.into_iter().flat_map(|kind| [(kind, 5.5), (kind, 9.0)]) {
            let gear = organs(&[(kind, 0.0), (OrganKind::Flagellum, PI)]);
            let mut bodies = [
                body(Vec2::new(-6.0, 0.2), 0.0, Vec2::new(speed, 0.0), &gear),
                body(Vec2::new(1.0, 0.0), PI * 0.5, Vec2::ZERO, &organs(&[(OrganKind::Flagellum, PI)])),
            ];
            let mut worst = 0.0_f32;
            drift(&mut bodies, 2.0, |b| {
                for (own, other) in [(&b[0], &b[1]), (&b[1], &b[0])] {
                    let tips = own.rods.iter().map(|r| span(own, r).1);
                    let strands = own.tails.iter().filter(|_| speed < TRAMPLE_SPEED).flat_map(|t| t.points[1..].iter().map(|n| n.pos));
                    for p in own.nodes.iter().map(|n| n.pos).chain(tips).chain(strands) {
                        if other.contains(p) {
                            worst = worst.max(other.nearest_surface(p).distance);
                        }
                    }
                }
            });
            assert!(worst < 0.16, "{kind:?} at {speed} sank {worst} into the other cell");
        }
    }

    fn ram(armor: &[(OrganKind, f32)], offset: f32) -> (f32, Vec<(f32, f32)>) {
        let spear = organs(&[(OrganKind::Spike, 0.0), (OrganKind::Flagellum, PI)]);
        let mut bodies = [
            body(Vec2::new(-6.0, offset), 0.0, Vec2::new(13.0, 0.0), &spear),
            body(Vec2::new(0.5, 0.0), PI * 0.5, Vec2::ZERO, &organs(armor)),
        ];
        let drive = Drive { paralysed: true, ..Drive::default() };
        let mut water = FluidGrid::new(72.0);
        let (mut deepest, mut landed) = (0.0_f32, Vec::new());
        for _ in 0..90 {
            let mut actors: Vec<Actor> =
                bodies.iter_mut().enumerate().map(|(index, body)| Actor { index, y: 0.0, drive, body }).collect();
            let strikes = step_actors(&mut actors, &mut water, 1000.0, 1.0 / 60.0);
            let (root, tip) = span(&bodies[0], &bodies[0].rods[0]);
            let entry = bodies[1].entry(root, tip);
            deepest = deepest.max(entry.as_ref().map_or(0.0, |e| e.distance));
            if let (Some(s), Some(e)) = (strikes.last(), entry) {
                landed.push((s.mount, e.mount()));
            }
        }
        (deepest, landed)
    }

    #[test]
    fn spike_stops_shallow_in_flesh_and_outside_armor_and_strikes_where_it_enters() {
        for offset in [-0.7, -0.3, 0.0, 0.3, 0.7] {
            let (flesh, landed) = ram(&[], offset);
            assert!((0.25..0.80).contains(&flesh), "offset {offset}: spike sank {flesh} into flesh");
            assert!(landed.iter().all(|(hit, hole)| angle_between(*hit, *hole) < 0.15), "offset {offset}: {landed:?}");
            let (plate, _) = ram(&[(OrganKind::Armor, PI * 0.5)], offset);
            assert!(plate < 0.12, "offset {offset}: spike sank {plate} into armor");
        }
    }

    #[test]
    fn a_blade_bites_with_its_owners_drive_along_the_edge_and_never_with_spin() {
        let mut rng = Rng::new(17);
        for case in 0..500 {
            let gear = organs(&[(OrganKind::Spike, 0.0), (OrganKind::Flagellum, PI)]);
            let (speed, slant, retreat) = (rng.range(1.0, 16.0), rng.range(-PI, PI), rng.range(-16.0, 16.0));
            let mut wielder = body(Vec2::ZERO, 0.0, Vec2::from_angle(slant) * speed, &gear);
            let mut target = body(Vec2::new(3.0, 0.0), PI, Vec2::ZERO, &gear);
            let (root, tip) = span(&wielder, &wielder.rods[0]);
            let stab = |a: &SoftBody, b: &SoftBody| stab_speed(a, b, tip, tip - root);
            target.align(target.com, Vec2::new(retreat, 0.0), target.angle, 0.0);
            let drive = stab(&wielder, &target);
            let own = speed * slant.cos();
            assert!((drive - (own - retreat).min(own * COMMITMENT).max(0.0)).abs() < 0.01, "case {case}: {drive} at {speed} aslant {slant}, rival leaving at {retreat}");
            wielder.align(wielder.com, wielder.vel, wielder.angle, rng.range(-8.0, 8.0));
            assert!((stab(&wielder, &target) - drive).abs() < 0.01, "case {case}: spinning sharpened the blade");
        }
    }

    fn top_speed(tails: usize, plates: usize) -> f32 {
        let mut kit = vec![(OrganKind::Spike, 0.0)];
        kit.extend([PI, 2.7, -2.7, 2.2, -2.2].into_iter().take(tails).map(|at| (OrganKind::Flagellum, at)));
        kit.extend([PI * 0.5, -PI * 0.5, 0.0, PI].into_iter().take(plates).map(|at| (OrganKind::Armor, at)));
        let mut cell = body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&kit));
        let vigor = (2.26 / cell.mass).powf(0.8);
        let drive = Drive { throttle: 1.0, viscosity: 1.0, vigor, ..Drive::default() };
        let mut water = FluidGrid::new(72.0);
        for _ in 0..180 {
            step_actors(&mut [Actor { index: 0, y: 0.0, drive, body: &mut cell }], &mut water, 1000.0, 1.0 / 60.0);
        }
        cell.vel.len()
    }

    #[test]
    fn every_extra_tail_is_faster_and_every_pair_of_plates_slower() {
        let tails: Vec<f32> = (1..=5).map(|count| top_speed(count, 0)).collect();
        assert!(tails.windows(2).all(|pair| pair[1] > pair[0] + 0.3), "{tails:?}");
        assert!(tails[1] > tails[0] * 1.15 && tails[3] > tails[0] * 1.4, "{tails:?}");
        let (two, four) = (top_speed(1, 2) / tails[0], top_speed(1, 4) / tails[0]);
        assert!((0.68..0.82).contains(&two) && (0.50..0.66).contains(&four), "two plates keep {two}, four keep {four}");
    }

    #[test]
    fn repeated_blows_breach_armor_only_where_they_land() {
        let mut cell = body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&[(OrganKind::Armor, PI * 0.5)]));
        cell.crack(PI * 0.5 + 0.4, 0.5);
        assert!(cell.plated_at(PI * 0.5 + 0.4));
        cell.crack(PI * 0.5 + 0.4, 0.5);
        assert!(!cell.plated_at(PI * 0.5 + 0.4));
        assert!(cell.plated_at(PI * 0.5 - 0.4));
    }

    #[test]
    fn bite_removes_real_volume_and_the_body_grows_it_back() {
        let mut bodies = [body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&[]))];
        let whole = bodies[0].area();
        let radius = |b: &SoftBody, mount: f32| (b.mount_point(mount) - b.origin()).len();
        let (flank, far) = (radius(&bodies[0], PI * 0.5), radius(&bodies[0], -PI * 0.5));
        bodies[0].wound(PI * 0.5, 1.0);
        drift(&mut bodies, 1.0, |_| {});
        assert!(radius(&bodies[0], PI * 0.5) < flank * 0.72, "the crater must be deep");
        assert!((radius(&bodies[0], -PI * 0.5) / far - 1.0).abs() < 0.05, "the far flank must stay intact");
        assert!(bodies[0].area() < whole * 0.95);
        bodies[0].heal(1.0);
        drift(&mut bodies, 1.0, |_| {});
        assert!((bodies[0].area() / whole - 1.0).abs() < 0.02);
    }

    #[test]
    fn a_wound_reads_as_deep_as_it_is_carved_and_only_where_it_was_carved() {
        let mount = PI * 0.5;
        let mut bodies = [body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&[]))];
        let radius = |b: &SoftBody| (b.mount_point(mount) - b.origin()).len();
        let whole = radius(&bodies[0]);
        assert_eq!(bodies[0].max_wound(), 0.0);
        for severity in [0.5, 1.0] {
            bodies[0].wound(mount, 0.5);
            let cell = &bodies[0];
            assert!((cell.wound_at(mount) - severity).abs() < 1e-5, "{} at {severity}", cell.wound_at(mount));
            assert!((cell.max_wound() - severity).abs() < 1e-5);
            assert!(cell.wound_at(mount + PI) < 1e-6);
            let (node, next) = (cell.wound_at(mount), cell.wound_at(mount + TAU / NODES as f32));
            let between = cell.wound_at(mount + PI / NODES as f32);
            assert!((between - (node + next) * 0.5).abs() < 1e-5, "{between} between {node} and {next}");
            drift(&mut bodies, 1.0, |_| {});
            let left = radius(&bodies[0]) / whole;
            assert!((left - (1.0 - WOUND_DEPTH * severity)).abs() < 0.05, "{left} of the radius left at {severity}");
        }
    }

    #[test]
    fn a_crater_down_to_the_nucleus_never_upsets_a_body() {
        for kit in [&[][..], &STARTER, &THREE_TAILS, &TANK] {
            for mount in [0.0, PI * 0.5, PI, -PI * 0.5] {
                let mut pool = Pool::with(kit);
                pool.cell.wound(mount, 1.0);
                for _ in 0..180 {
                    pool.tick(Vec2::new(0.0, 1.0), 1.0, 2.0);
                    let cell = &pool.cell;
                    cell.each_node(|n| assert!(n.pos.len().is_finite() && n.vel.len() < 150.0, "crater at {mount}: {n:?}"));
                    let fill = cell.area() / cell.rest_area();
                    assert!((fill - 1.0).abs() < 0.03, "crater at {mount}: filled {fill}");
                }
            }
        }
    }

    #[test]
    fn a_cell_carved_all_round_stays_finite() {
        for kit in [&[][..], &STARTER, &THREE_TAILS, &TANK] {
            let mut pool = Pool::with(kit);
            pool.cell.wounds = [1.0; NODES];
            for _ in 0..600 {
                pool.tick(Vec2::new(0.0, 1.0), 1.0, 2.0);
                pool.cell.each_node(|n| assert!(n.pos.len().is_finite() && n.vel.len().is_finite(), "{n:?}"));
            }
        }
    }

    #[test]
    fn off_center_hit_spins_the_victim_and_central_hit_does_not() {
        let spin_after = |offset: f32| {
            let mut bodies = [
                body(Vec2::new(0.0, -5.0), PI * 0.5, Vec2::new(0.0, 9.0), &organs(&[])),
                body(Vec2::new(-offset, 0.0), 0.0, Vec2::ZERO, &organs(&[])),
            ];
            drift(&mut bodies, 1.0, |_| {});
            bodies[1].spin
        };
        assert!(spin_after(0.0).abs() < 0.35, "central hit spin {}", spin_after(0.0));
        assert!(spin_after(0.8) > 0.8, "nose hit spin {}", spin_after(0.8));
        assert!(spin_after(-0.8) < -0.8, "rear hit spin {}", spin_after(-0.8));
    }

    #[test]
    fn membrane_dents_under_impact_and_recovers_its_shape_and_area() {
        let mut bodies = [
            body(Vec2::new(0.0, -4.0), PI * 0.5, Vec2::new(0.0, 12.0), &organs(&[])),
            body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&[])),
        ];
        let deformation = |b: &SoftBody| {
            (0..NODES).map(|i| (rotate(b.nodes[i].pos - b.com, -b.angle) - b.rest[i]).len()).fold(0.0, f32::max)
        };
        let mut deepest = 0.0_f32;
        drift(&mut bodies, 3.0, |b| deepest = deepest.max(deformation(&b[1])));
        assert!(deepest > 0.12, "impact must visibly dent the membrane, dent {deepest}");
        assert!(deformation(&bodies[1]) < 0.05, "shape must recover, left {}", deformation(&bodies[1]));
        assert!((bodies[1].area() / bodies[1].rest_area() - 1.0).abs() < 0.03);
    }

    const STARTER: [(OrganKind, f32); 2] = [(OrganKind::Spike, 0.0), (OrganKind::Flagellum, PI)];
    const THREE_TAILS: [(OrganKind, f32); 4] =
        [(OrganKind::Spike, 0.0), (OrganKind::Flagellum, PI), (OrganKind::Flagellum, 2.7), (OrganKind::Flagellum, -2.7)];
    const TANK: [(OrganKind, f32); 4] =
        [(OrganKind::Spike, 0.0), (OrganKind::Flagellum, PI), (OrganKind::Armor, PI * 0.5), (OrganKind::Armor, -PI * 0.5)];

    const BASE_MASS: f32 = 2.0;

    struct Pool {
        cell: SoftBody,
        water: FluidGrid,
        time: f32,
    }

    impl Pool {
        fn with(kit: &[(OrganKind, f32)]) -> Self {
            Self { cell: SoftBody::new(Vec2::ZERO, 0.0, 1.29, BASE_MASS, &organs(kit)), water: FluidGrid::new(72.0), time: 0.0 }
        }

        fn tick(&mut self, wish: Vec2, charge: f32, goal: f32) {
            let dt = 1.0 / 60.0;
            let steer = crate::ai::steer(self.cell.angle, self.cell.spin, goal);
            let vigor = (2.26 / self.cell.mass).powf(0.8).min(1.0);
            let drive = Drive { wish, charge, steer, vigor, viscosity: 1.0, ..Drive::default() };
            step_actors(&mut [Actor { index: 0, y: 0.0, drive, body: &mut self.cell }], &mut self.water, 1000.0, dt);
            self.water.step(dt, self.time);
            self.time += dt;
        }

        fn swim(&mut self, wish: Vec2, charge: f32, seconds: f32) {
            for _ in 0..(seconds * 60.0) as usize {
                self.tick(wish, charge, 0.0);
            }
        }

        fn seconds_until(&mut self, wish: Vec2, done: impl Fn(&SoftBody) -> bool) -> f32 {
            let start = self.time;
            while !done(&self.cell) && self.time - start < 5.0 {
                self.tick(wish, 0.0, 0.0);
            }
            self.time - start
        }
    }

    fn cruise(kit: &[(OrganKind, f32)], wish: Vec2, charge: f32) -> f32 {
        let mut pool = Pool::with(kit);
        pool.swim(wish, charge, 1.0);
        let from = pool.cell.com;
        pool.swim(wish, charge, 1.0);
        let made = pool.cell.com - from;
        assert!(made.normalized().dot(wish.normalized()) > 0.99, "{wish:?} carried the cell along {made:?}");
        made.len()
    }

    #[test]
    fn a_cell_swims_anywhere_it_wishes_fastest_ahead_and_slowest_astern() {
        for kit in [&STARTER[..], &THREE_TAILS, &TANK] {
            let [ahead, aside, astern] = [0.0, PI * 0.5, PI].map(|way| cruise(kit, Vec2::from_angle(way), 0.0));
            assert!((0.85..0.94).contains(&(aside / ahead)), "{ahead} ahead, {aside} aside");
            assert!((0.75..0.84).contains(&(astern / ahead)), "{ahead} ahead, {astern} astern");
        }
        let [starter, swift, tank] = [&STARTER[..], &THREE_TAILS, &TANK].map(|kit| cruise(kit, Vec2::from_angle(0.0), 0.0));
        assert!((8.0..9.5).contains(&starter), "a starter cruises at {starter}");
        assert!(swift > starter * 1.2 && tank < starter * 0.85, "{swift} on three tails, {starter} on one, {tank} in armor");
    }

    #[test]
    fn a_counter_strafe_reverses_crisply_and_letting_go_glides_to_a_stop() {
        for (kit, limit) in [(&STARTER[..], 0.3), (&THREE_TAILS, 0.3), (&TANK, 0.33)] {
            let right = Vec2::new(0.0, 1.0);
            let top = cruise(kit, right, 0.0);
            let mut pool = Pool::with(kit);
            let start = pool.seconds_until(right, |b| b.vel.y > top * 0.9);
            pool.swim(right, 0.0, 1.0);
            let still = pool.seconds_until(-right, |b| b.vel.y <= 0.0);
            let back = still + pool.seconds_until(-right, |b| b.vel.y < top * -0.9);
            assert!(start > 0.08 && start < 0.3, "took {start} s to start");
            assert!(still > 0.04 && still < 0.3 && back < limit, "still after {still} s, reversed after {back} s");
            pool.swim(Vec2::new(1.0, 0.0), 0.0, 1.0);
            let from = pool.cell.com;
            let stop = pool.seconds_until(Vec2::ZERO, |b| b.vel.len() < 0.6);
            let glide = (pool.cell.com - from).len();
            assert!(stop > 0.15 && stop < 0.8 && glide > 0.4, "stopped after {stop} s and {glide} u");
        }
    }

    #[test]
    fn the_nose_snaps_to_a_goal_without_swinging_past_it() {
        for kit in [&STARTER[..], &THREE_TAILS, &TANK] {
            let wishes = [Vec2::ZERO, Vec2::new(0.0, 1.0), Vec2::new(-0.7, 0.7)];
            for (wish, goal) in wishes.into_iter().flat_map(|wish| [0.6, 1.5, 2.8].map(|goal| (wish, goal))) {
                let mut pool = Pool::with(kit);
                pool.swim(wish, 0.0, 0.5);
                let (mut past, mut settled) = (0.0_f32, 0.0);
                for tick in 1..=60 {
                    pool.tick(wish, 0.0, goal);
                    let ahead = crate::world::wrap_angle(pool.cell.angle - goal);
                    past = past.max(if ahead.abs() < 1.0 { ahead } else { 0.0 });
                    settled = if ahead.abs() > 0.12 { tick as f32 / 60.0 } else { settled };
                }
                assert!(past < 0.12, "{goal} under {wish:?}: swung {past} past");
                assert!(settled < 0.7, "{goal} under {wish:?}: took {settled} s");
            }
        }
    }

    #[test]
    fn a_charge_draws_the_nose_back_and_slows_the_cell() {
        let length = |charge: f32| {
            let mut pool = Pool::with(&STARTER);
            pool.swim(Vec2::ZERO, charge, 0.6);
            assert!(pool.cell.com.len() < 0.1 && pool.cell.angle.abs() < 0.05, "a charge must not shove the cell");
            (pool.cell.nodes[0].pos - pool.cell.nodes[NODES / 2].pos).len()
        };
        let [calm, half, full] = [0.0, 0.5, 1.0].map(length);
        assert!(half < calm * 0.95 && full < half * 0.95 && full > calm * 0.75, "{calm} long, {half} half charged, {full} charged");
        let ahead = Vec2::new(1.0, 0.0);
        let slowed = cruise(&STARTER, ahead, 1.0) / cruise(&STARTER, ahead, 0.0);
        assert!((0.50..0.60).contains(&slowed), "a charging cell keeps {slowed} of its speed");
    }

    #[test]
    fn letting_go_brakes_a_stroll_harder_than_a_dash_and_a_paralysed_cell_ignores_every_wish() {
        let kept = |speed: f32, swam: f32| {
            let mut pool = Pool::with(&STARTER);
            pool.swim(Vec2::new(1.0, 0.0) * swam, 0.0, 0.1);
            pool.cell.align(Vec2::ZERO, Vec2::new(speed, 0.0), 0.0, 0.0);
            pool.swim(Vec2::ZERO, 0.0, 0.1);
            pool.cell.vel.len() / speed
        };
        let [dash, stroll] = [16.0, 6.0].map(|speed| kept(speed, 1.0) / kept(speed, 0.0));
        assert!(dash > 0.92 && stroll < 0.8, "the brake leaves {dash} of a dash and {stroll} of a stroll");
        let mut cell = body(Vec2::ZERO, 0.0, Vec2::ZERO, &organs(&STARTER));
        let mut water = FluidGrid::new(72.0);
        let drive = Drive { wish: Vec2::new(0.0, 1.0), charge: 1.0, vigor: 1.0, viscosity: 1.0, paralysed: true, ..Drive::default() };
        for _ in 0..60 {
            step_actors(&mut [Actor { index: 0, y: 0.0, drive, body: &mut cell }], &mut water, 1000.0, 1.0 / 60.0);
        }
        assert!(cell.vel.len() < 0.05, "a stunned cell swam at {:?}", cell.vel);
    }

    #[test]
    fn frantic_keys_mouse_and_charges_never_break_a_body() {
        let mut rng = Rng::new(5);
        for kit in [&[][..], &STARTER, &THREE_TAILS, &TANK] {
            let mut pool = Pool::with(kit);
            let whole = pool.cell.area();
            for case in 0..80 {
                let wish = Vec2::from_angle(rng.range(-PI, PI)) * rng.range(0.0, 1.0);
                let (charge, goal) = (rng.range(0.0, 1.0), rng.range(-PI, PI));
                for _ in 0..5 {
                    pool.tick(wish, charge, goal);
                }
                let cell = &pool.cell;
                cell.each_node(|n| assert!(n.pos.len().is_finite() && n.vel.len() < 150.0, "case {case}: {n:?}"));
                assert!(cell.vel.len() < 16.0 && cell.spin.abs() < 14.0, "case {case}: {:?} spinning {}", cell.vel, cell.spin);
                assert!((cell.area() / whole - 1.0).abs() < 0.12, "case {case}: area {} of {whole}", cell.area());
            }
        }
    }
}
