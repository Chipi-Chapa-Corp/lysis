use crate::hit::LAST_BREATH;
use crate::morsel::{Meeting, Morsel};
use crate::types::*;
use crate::world::*;

const DIGEST_SECONDS: f32 = 2.8;
const POPULATION: usize = 75;
const LARDER: usize = 24;
const NIBBLE_SECONDS: f32 = 0.24;
const NIBBLE_SHRINK: f32 = 0.80;
const STING_SECONDS: f32 = 1.3;
const NIBBLE_SHARE: f32 = 0.3;
const ROT_ONSET_TTL: f32 = 44.0;
const ROT_SECONDS: f32 = 4.5;
const ROTTEN_MEAT: f32 = 4.0;
const REMEDY_DNA: f32 = 2.0;
const JOSTLE_RESTITUTION: f32 = 0.35;
const JOSTLE_BUCKETS: usize = 512;
const MAX_MOUTHS: usize = MAX_ORGANS + 1;

enum Meal {
    Protein(f32),
    Remedy { dna: f32, regrowth: f32, mending: f32 },
    Poison { wound: f32 },
}

#[derive(Clone, Copy)]
struct Hunter {
    index: usize,
    peer: i32,
    pos: Vec2,
    com: Vec2,
    y: f32,
    gape: f32,
    interact_r: f32,
    mouth_count: usize,
    mouths: [f32; MAX_MOUTHS],
}

impl Hunter {
    #[inline]
    fn mouths(&self) -> &[f32] {
        &self.mouths[..self.mouth_count]
    }
}

#[derive(Clone, Copy)]
struct FlockProxy {
    prim_idx: usize,
    pos: Vec2,
    vel: Vec2,
    y: f32,
    radius: f32,
    species: PrimitiveSpecies,
}

const FLOCK_BUCKETS: usize = 512;

struct EcoScratch {
    active_prim: Vec<usize>,
    free_prey: Vec<usize>,
    free_food: Vec<usize>,
    morsels: Vec<Morsel>,
    heights: Vec<f32>,
    moved: Vec<bool>,
    jostle_heads: [i32; JOSTLE_BUCKETS],
    jostle_dirty: Vec<u16>,
    jostle_next: Vec<i32>,
    flock_proxies: Vec<FlockProxy>,
    flock_heads: [i32; FLOCK_BUCKETS],
    flock_dirty: Vec<u16>,
    flock_next: Vec<i32>,
    hunters: Vec<Hunter>,
    rotten: Vec<(Vec2, f32, Vec2)>,
}

impl EcoScratch {
    fn new() -> Self {
        Self {
            active_prim: Vec::with_capacity(128),
            free_prey: Vec::with_capacity(128),
            free_food: Vec::with_capacity(64),
            morsels: Vec::with_capacity(192),
            heights: Vec::with_capacity(192),
            moved: Vec::with_capacity(192),
            jostle_heads: [-1; JOSTLE_BUCKETS],
            jostle_dirty: Vec::with_capacity(192),
            jostle_next: Vec::with_capacity(192),
            flock_proxies: Vec::with_capacity(128),
            flock_heads: [-1; FLOCK_BUCKETS],
            flock_dirty: Vec::with_capacity(128),
            flock_next: Vec::with_capacity(128),
            hunters: Vec::with_capacity(8),
            rotten: Vec::new(),
        }
    }
}

std::thread_local! {
    static ECO_SCRATCH: core::cell::RefCell<EcoScratch> = core::cell::RefCell::new(EcoScratch::new());
}

#[inline]
fn jostle_bucket(cx: i32, cy: i32) -> usize {
    (cx.wrapping_mul(73856093).wrapping_add(cy.wrapping_mul(19349663)) as usize) & (JOSTLE_BUCKETS - 1)
}

#[inline]
fn fast_sin_cos(x: f32) -> (f32, f32) {
    const INV_TAU: f32 = 1.0 / core::f32::consts::TAU;
    let k = (x * INV_TAU).round();
    let mut r = x - k * core::f32::consts::TAU;
    let mut cos_sign = 1.0_f32;
    if r > core::f32::consts::FRAC_PI_2 {
        r = core::f32::consts::PI - r;
        cos_sign = -1.0;
    } else if r < -core::f32::consts::FRAC_PI_2 {
        r = -core::f32::consts::PI - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let s = r * (1.0 + r2 * (-0.16666667 + r2 * (0.008333331 - 0.000198409 * r2)));
    let c = cos_sign * (1.0 + r2 * (-0.5 + r2 * (0.041666664 - 0.0013888397 * r2)));
    (s, c)
}

#[inline]
fn fast_from_angle(a: f32) -> Vec2 {
    let (s, c) = fast_sin_cos(a);
    Vec2::new(c, s)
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
        r = core::f32::consts::PI - r;
    }
    r.copysign(y)
}

impl PrimitiveSpecies {
    fn top_speed(self) -> f32 {
        match self {
            Self::Photocyte => 0.5,
            Self::Flagellate => 4.6,
            Self::Scavenger => 2.2,
            Self::Parasite => 7.4,
            Self::PlayerClone => 8.8,
        }
    }

    fn acceleration(self) -> f32 {
        match self {
            Self::Photocyte => 0.5,
            Self::Flagellate => 9.0,
            Self::Scavenger => 3.4,
            Self::Parasite => 13.0,
            Self::PlayerClone => 15.0,
        }
    }

    fn turn_rate(self) -> f32 {
        match self {
            Self::Photocyte => 0.0,
            Self::Scavenger => 18.0,
            _ => 60.0,
        }
    }

    fn nutrition(self) -> f32 {
        match self {
            Self::Photocyte => 3.0,
            Self::Flagellate => 5.5,
            Self::Scavenger => 3.0,
            Self::Parasite => 8.0,
            Self::PlayerClone => 10.0,
        }
    }

    fn meal(self, share: f32) -> Meal {
        let dna = self.nutrition() * share;
        match self {
            Self::Photocyte | Self::Flagellate | Self::PlayerClone => Meal::Protein(dna),
            Self::Scavenger => Meal::Remedy { dna, regrowth: 0.12 * share, mending: 0.12 * share },
            Self::Parasite => Meal::Poison { wound: 0.16 * share },
        }
    }

    fn size(self, rng: &mut Rng) -> f32 {
        match self {
            Self::Photocyte => rng.range(0.55, 0.95),
            Self::Flagellate => rng.range(0.42, 0.60),
            Self::Scavenger => rng.range(0.66, 0.86),
            Self::Parasite => 0.44,
            Self::PlayerClone => 0.78,
        }
    }

    fn plumpness(self) -> f32 {
        match self {
            Self::Photocyte => 0.92,
            Self::Flagellate => 0.55,
            Self::Scavenger => 0.80,
            Self::Parasite | Self::PlayerClone => 0.70,
        }
    }

    fn sting(self) -> f32 {
        match self {
            Self::Parasite => 5.5,
            Self::PlayerClone => 4.0,
            _ => 0.0,
        }
    }
}

impl Primitive {
    #[inline]
    fn morsel(&self) -> Morsel {
        let radius = self.radius * self.species.plumpness();
        Morsel { pos: self.pos, vel: self.vel, radius, mass: radius * radius * 0.45, slips_past_blades: false }
    }
}

impl Pickup {
    #[inline]
    pub(crate) fn size(&self) -> f32 {
        match self.kind {
            PickupKind::Biomass => 0.26 + 0.012 * self.value.min(20.0),
            PickupKind::TornOrgan => 0.62,
            PickupKind::Flesh => 0.17 + 0.030 * self.value.min(10.0),
            PickupKind::Heal => 0.34,
        }
    }

    fn meal(&self) -> Option<Meal> {
        match self.kind {
            PickupKind::Biomass | PickupKind::Flesh => Some(Meal::Protein(self.value)),
            PickupKind::Heal => Some(Meal::Remedy { dna: REMEDY_DNA, regrowth: 0.16, mending: 0.15 }),
            PickupKind::TornOrgan => None,
        }
    }

    #[inline]
    fn morsel(&self) -> Morsel {
        Morsel { pos: self.pos, vel: self.vel, radius: self.size() * 0.75, mass: 0.08, slips_past_blades: true }
    }
}

impl PlayerCell {
    #[inline]
    pub(crate) fn follow_body(&mut self) {
        self.vel = self.body.vel;
        self.ang_vel = self.body.spin;
    }
}

impl WorldSim {
    fn fill_hunters(&self, out: &mut Vec<Hunter>) {
        out.clear();
        let n = self.players.len();
        let rev = self.tick % 2 == 1;
        for step in 0..n {
            let index = if rev { n - 1 - step } else { step };
            let p = &self.players[index];
            if !p.alive {
                continue;
            }
            let mut mouths = [0.0_f32; MAX_MOUTHS];
            mouths[0] = 0.0;
            let mut mouth_count = 1;
            for o in &p.organs {
                if o.kind == OrganKind::Mandible && mouth_count < MAX_MOUTHS {
                    mouths[mouth_count] = o.angle_offset;
                    mouth_count += 1;
                }
            }
            let com = p.body.com;
            let reach = p.body.reach();
            let tail_r = if p.body.tails.is_empty() { 0.0 } else { (1.4 * p.body.stretch.max(1.0) + 6.27) * p.body.scale };
            let interact_r = (reach + 1.9 * p.body.scale).max(tail_r) + 0.35;
            out.push(Hunter {
                index,
                peer: p.peer_id,
                pos: p.pos,
                com,
                y: p.y,
                gape: p.gape(),
                interact_r,
                mouth_count,
                mouths,
            });
        }
    }

    fn swallow(&self, captor: i32, digest: f32, pos: &mut Vec2, y: &mut f32, vel: &mut Vec2, dt: f32) -> bool {
        let Some(p) = self.players.iter().find(|p| p.peer_id == captor && p.alive) else {
            return false;
        };
        let along = (digest * 1.25).min(1.0) * core::f32::consts::PI;
        let goal = p.body.from_rest(Vec2::new(0.58 * along.cos(), 0.30 * along.sin()));
        let carried = p.body.point_velocity(*pos);
        *vel += ((goal - *pos) * 70.0 + (carried - *vel) * 15.0) * dt;
        *pos += *vel * dt;
        *y += (p.y - *y) * (9.0 * dt).min(1.0);
        true
    }

    fn feed(&mut self, peer: i32, meal: Meal) {
        let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer && p.alive) else { return };
        match meal {
            Meal::Protein(dna) => p.dna += dna,
            Meal::Remedy { dna, regrowth, mending } => {
                p.dna += dna;
                p.body.heal(regrowth);
                p.mend(p.max_hp * mending);
            }
            Meal::Poison { wound } => {
                p.body.wound(0.0, wound);
                p.hit_flash = 0.7;
            }
        }
    }

    pub(crate) fn step_primitives(&mut self, dt: f32) {
        ECO_SCRATCH.with(|cell| {
            let mut scratch = cell.borrow_mut();
            self.jostle_and_index(&mut scratch);
            self.fill_hunters(&mut scratch.hunters);

            let arena_r = self.arena_radius;
            let arena_r2 = arena_r * arena_r;
            let warn_r = (arena_r - 3.0).max(0.0);
            let warn_r2 = warn_r * warn_r;
            let depth_alpha = (dt * 1.2).min(1.0);
            let inv_digest = dt / DIGEST_SECONDS;

            let active_len = scratch.active_prim.len();
            let hunters_len = scratch.hunters.len();

            for a in 0..active_len {
                let i = scratch.active_prim[a];
                let mut m = self.primitives[i].clone();
                if m.captor != 0 {
                    if self.swallow(m.captor, m.digest, &mut m.pos, &mut m.y, &mut m.vel, dt) {
                        m.digest += inv_digest;
                        m.active = m.digest < 1.0;
                    } else {
                        m.captor = 0;
                        m.digest = 0.0;
                    }
                    self.primitives[i] = m;
                    continue;
                }

                let species = m.species;
                let mut steer = flock_cached(&scratch, i, &m);
                if species != PrimitiveSpecies::Photocyte {
                    steer += instinct(&m, &scratch.hunters[..hunters_len]);
                }
                m.stun = (m.stun - dt).max(0.0);
                m.chewed = (m.chewed - dt).max(0.0);
                let top = species.top_speed();
                m.phase += dt * (2.5 + top * 0.45);
                steer += fast_from_angle(m.phase * 0.35 + i as f32) * 1.5;
                let pos_sq = m.pos.len_sq();
                if pos_sq > warn_r2 {
                    steer += m.pos * (-12.0 / pos_sq.sqrt());
                }

                let push = species.acceleration();
                let effort = if m.stun > 0.0 { 0.0 } else { 1.0 };
                let want = steer.clamp_len(push);
                let thrust = if species == PrimitiveSpecies::Photocyte {
                    want
                } else {
                    let nose = fast_from_angle(m.heading);
                    nose * want.dot(nose).max(want.len() * 0.12)
                };
                let slip = m.vel - self.fluid.sample(m.pos);
                m.vel += (thrust * effort - slip * (push / top)) * dt;
                let next_pos = m.pos + m.vel * dt;
                m.pos = if next_pos.len_sq() > arena_r2 { next_pos.clamp_len(arena_r) } else { next_pos };

                let turn_rate = species.turn_rate();
                if turn_rate != 0.0 {
                    let heading_error = wrap_angle(fast_atan2(want.y, want.x) - m.heading);
                    m.spin += (heading_error * turn_rate * effort - m.spin * 9.0) * dt;
                    m.heading = wrap_angle(m.heading + m.spin * dt);
                } else if m.spin != 0.0 {
                    m.spin += -m.spin * 9.0 * dt;
                    m.heading = wrap_angle(m.heading + m.spin * dt);
                }

                let target_y = m.target_depth.y_height();
                if m.y != target_y {
                    m.y += (target_y - m.y) * depth_alpha;
                }

                let depth = m.y;
                let m_r = m.radius;
                for h_idx in 0..hunters_len {
                    let h = &scratch.hunters[h_idx];
                    let lim = h.interact_r + m_r;
                    if (m.pos - h.com).len_sq() >= lim * lim || (h.y - depth).abs() >= 4.2 {
                        continue;
                    }
                    let hunter = *h;
                    self.encounter(&hunter, &mut m, dt);
                    if m.captor != 0 || !m.active {
                        break;
                    }
                }
                self.primitives[i] = m;
            }
        });

        if self.wilds_enabled && self.tick % 20 == 0 {
            self.replenish();
        }
    }

    fn encounter(&mut self, h: &Hunter, m: &mut Primitive, dt: f32) {
        let hostile = m.species == PrimitiveSpecies::PlayerClone && m.owner_peer != h.peer || m.species == PrimitiveSpecies::Parasite;
        let kin = m.species == PrimitiveSpecies::PlayerClone && !hostile;
        let mouths: &[f32] = if kin { &[] } else { h.mouths() };
        let mut morsel = m.morsel();
        let p = &mut self.players[h.index];
        if morsel.radius <= h.gape {
            p.body.inhale(&mut morsel, mouths, dt);
        }
        let meeting = p.body.meet(&mut morsel, mouths);
        p.follow_body();
        (m.pos, m.vel) = (morsel.pos, morsel.vel);
        match meeting {
            Meeting::Apart => {}
            Meeting::Mouthed if morsel.radius <= h.gape => {
                self.engulf(h.peer, m);
            }
            Meeting::Mouthed => {
                m.vel = p.body.point_velocity(m.pos);
                if m.chewed == 0.0 {
                    self.nibble(h.peer, m);
                }
            }
            Meeting::Stabbed { slot, speed } if !kin && m.chewed == 0.0 => {
                let sharpness = p.organs[slot].level as f32;
                m.hp -= (2.0 + speed * 1.7) * sharpness;
                m.stun = 0.5;
                m.chewed = NIBBLE_SECONDS;
                let carried = p.body.point_velocity(m.pos);
                self.events.push(SimEvent::at(EVENT_BITE, m.pos, m.y, h.peer as f32, m.species as u8 as f32));
                if m.hp <= 0.0 {
                    m.active = false;
                    self.rupture(m, carried);
                }
            }
            Meeting::Shoved { mount } if hostile && m.chewed == 0.0 => {
                m.chewed = STING_SECONDS;
                p.hp = (p.hp - m.species.sting()).max(LAST_BREATH.min(p.hp));
                p.hit_flash = 0.8;
                p.body.wound(mount, 0.06);
                let out = p.body.mount_dir(mount).angle();
                self.events.push(SimEvent::at(EVENT_PIERCE, m.pos, m.y, m.species.sting(), out));
            }
            Meeting::Stabbed { .. } | Meeting::Shoved { .. } => {}
        }
    }

    pub(crate) fn engulf(&mut self, peer: i32, m: &mut Primitive) {
        m.captor = peer;
        self.feed(peer, m.species.meal(1.0));
        self.events.push(SimEvent::at(EVENT_ENGULF, m.pos, m.y, peer as f32, m.species as u8 as f32));
    }

    pub(crate) fn nibble(&mut self, peer: i32, m: &mut Primitive) {
        m.chewed = NIBBLE_SECONDS;
        m.stun = NIBBLE_SECONDS * 2.0;
        m.radius *= NIBBLE_SHRINK;
        if let Some(bite) = self.spawn_flesh(m.pos, m.y, m.vel, m.species.nutrition() * NIBBLE_SHARE) {
            bite.captor = peer;
        }
        self.feed(peer, m.species.meal(NIBBLE_SHARE));
        self.events.push(SimEvent::at(EVENT_BITE, m.pos, m.y, peer as f32, m.species as u8 as f32));
    }

    pub(crate) fn rupture(&mut self, m: &Primitive, carried: Vec2) {
        self.events.push(SimEvent::at(EVENT_RUPTURE, m.pos, m.y, m.radius, m.species as u8 as f32));
        self.fluid.push(m.pos, carried * 0.05);
        if m.species == PrimitiveSpecies::Scavenger {
            self.spawn_pickup(PickupKind::Heal, OrganKind::Flagellum, m.pos, m.y, carried, REMEDY_DNA);
            return;
        }
        for k in 0..3 {
            let out = Vec2::from_angle(k as f32 * 2.1 + m.phase);
            self.spawn_flesh(m.pos + out * (m.radius * 0.4), m.y, carried + out * 2.2, m.species.nutrition() * 0.45);
        }
    }

    pub(crate) fn spawn_flesh(&mut self, pos: Vec2, y: f32, vel: Vec2, value: f32) -> Option<&mut Pickup> {
        self.spawn_pickup(PickupKind::Flesh, OrganKind::Flagellum, pos, y, vel, value)
    }

    fn jostle_and_index(&mut self, s: &mut EcoScratch) {
        s.active_prim.clear();
        s.free_prey.clear();
        s.free_food.clear();
        s.morsels.clear();
        s.heights.clear();

        let mut max_r = 0.0_f32;
        for (i, m) in self.primitives.iter().enumerate() {
            if m.active {
                s.active_prim.push(i);
                if m.captor == 0 {
                    let ms = m.morsel();
                    max_r = max_r.max(ms.radius);
                    s.free_prey.push(i);
                    s.morsels.push(ms);
                    s.heights.push(m.y);
                }
            }
        }
        for (i, k) in self.pickups.iter().enumerate() {
            if k.captor == 0 {
                let ms = k.morsel();
                max_r = max_r.max(ms.radius);
                s.free_food.push(i);
                s.morsels.push(ms);
                s.heights.push(k.y);
            }
        }

        let total = s.morsels.len();
        if total > 1 {
            let inv_cell = 1.0 / (max_r * 4.0).max(3.6);
            for &b in &s.jostle_dirty {
                s.jostle_heads[b as usize] = -1;
            }
            s.jostle_dirty.clear();
            if s.jostle_next.len() < total {
                s.jostle_next.resize(total, -1);
            }
            s.moved.clear();
            s.moved.resize(total, false);

            for idx in 0..total {
                let b_pos = s.morsels[idx].pos;
                let b_y = s.heights[idx];
                let fx = b_pos.x * inv_cell;
                let fy = b_pos.y * inv_cell;
                let cx = fx.floor() as i32;
                let cy = fy.floor() as i32;
                let ox = if fx - cx as f32 >= 0.5 { 1 } else { -1 };
                let oy = if fy - cy as f32 >= 0.5 { 1 } else { -1 };
                for dy in [0, oy] {
                    for dx in [0, ox] {
                        let bucket = jostle_bucket(cx + dx, cy + dy);
                        let mut cur = s.jostle_heads[bucket];
                        while cur >= 0 {
                            let j = cur as usize;
                            cur = s.jostle_next[j];
                            let (left, right) = s.morsels.split_at_mut(idx);
                            let a = &mut left[j];
                            let b = &mut right[0];
                            let limit = a.radius + b.radius;
                            if (s.heights[j] - b_y).abs() > limit {
                                continue;
                            }
                            let gap = b.pos - a.pos;
                            let d2 = gap.len_sq();
                            if d2 >= limit * limit || d2 < 1e-8 {
                                continue;
                            }
                            let distance = d2.sqrt();
                            let normal = gap * (1.0 / distance);
                            let inv_total = 1.0 / (a.mass + b.mass);
                            let closing = (a.vel - b.vel).dot(normal).max(0.0);
                            let impulse = closing * (1.0 + JOSTLE_RESTITUTION) * a.mass * b.mass * inv_total;
                            a.vel += normal * (-impulse / a.mass);
                            b.vel += normal * (impulse / b.mass);
                            let overlap = (limit - distance) * inv_total;
                            a.pos += normal * (-overlap * b.mass);
                            b.pos += normal * (overlap * a.mass);
                            s.moved[j] = true;
                            s.moved[idx] = true;
                        }
                    }
                }
                let bucket = jostle_bucket(cx, cy);
                if s.jostle_heads[bucket] < 0 {
                    s.jostle_dirty.push(bucket as u16);
                }
                s.jostle_next[idx] = s.jostle_heads[bucket];
                s.jostle_heads[bucket] = idx as i32;
            }

            let prey_len = s.free_prey.len();
            for (k, &i) in s.free_prey.iter().enumerate() {
                if s.moved[k] {
                    let m = s.morsels[k];
                    (self.primitives[i].pos, self.primitives[i].vel) = (m.pos, m.vel);
                }
            }
            for (k, &i) in s.free_food.iter().enumerate() {
                let idx = prey_len + k;
                if s.moved[idx] {
                    let m = s.morsels[idx];
                    (self.pickups[i].pos, self.pickups[i].vel) = (m.pos, m.vel);
                }
            }
        }

        for &b in &s.flock_dirty {
            s.flock_heads[b as usize] = -1;
        }
        s.flock_dirty.clear();
        s.flock_proxies.clear();
        let prey_len = s.free_prey.len();
        if s.flock_next.len() < prey_len {
            s.flock_next.resize(prey_len, -1);
        }
        for (p_idx, &i) in s.free_prey.iter().enumerate() {
            let m = &self.primitives[i];
            s.flock_proxies.push(FlockProxy {
                prim_idx: i,
                pos: m.pos,
                vel: m.vel,
                y: m.y,
                radius: m.radius,
                species: m.species,
            });
            let cx = (m.pos.x * 0.0625).floor() as i32;
            let cy = (m.pos.y * 0.0625).floor() as i32;
            let b = jostle_bucket(cx, cy);
            if s.flock_heads[b] < 0 {
                s.flock_dirty.push(b as u16);
            }
            s.flock_next[p_idx] = s.flock_heads[b];
            s.flock_heads[b] = p_idx as i32;
        }
    }

    pub(crate) fn clear_morsels_from(&mut self, player: usize) {
        let p = &mut self.players[player];
        let com = p.body.com;
        let base_r = p.body.reach() + 2.0;
        let near = |y: f32| (y - p.y).abs() < 4.2;
        for m in self.primitives.iter_mut().filter(|m| m.active && m.captor == 0 && near(m.y)) {
            let lim = base_r + m.radius;
            if (m.pos - com).len_sq() > lim * lim {
                continue;
            }
            let mut morsel = m.morsel();
            p.body.meet(&mut morsel, &[]);
            m.pos = morsel.pos;
        }
        for k in self.pickups.iter_mut().filter(|k| k.captor == 0 && near(k.y)) {
            let lim = base_r + 1.0;
            if (k.pos - com).len_sq() > lim * lim {
                continue;
            }
            let mut morsel = k.morsel();
            p.body.meet(&mut morsel, &[]);
            k.pos = morsel.pos;
        }
    }

    fn replenish(&mut self) {
        let alive = self.primitives.iter().filter(|m| m.active).count();
        let vacancies = POPULATION.saturating_sub(alive).min(3);
        for _ in 0..vacancies {
            let Some(slot) = self.primitives.iter().position(|m| !m.active) else { break };
            let species = match self.rng.next_f32() {
                r if r < 0.45 => PrimitiveSpecies::Photocyte,
                r if r < 0.82 => PrimitiveSpecies::Flagellate,
                r if r < 0.94 => PrimitiveSpecies::Scavenger,
                _ => PrimitiveSpecies::Parasite,
            };
            let pos = self.secluded_spot();
            let size = species.size(&mut self.rng);
            self.primitives[slot] = Primitive::spawn(species, pos, DepthLayer::Pelagic, size);
        }
        if self.pickups.len() < LARDER {
            let pos = self.secluded_spot();
            self.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, pos, DepthLayer::Pelagic.y_height(), Vec2::ZERO, 12.0);
        }
    }

    fn secluded_spot(&mut self) -> Vec2 {
        let mut spot = Vec2::ZERO;
        for _ in 0..8 {
            let a = self.rng.range(0.0, core::f32::consts::TAU);
            let d = self.rng.range(8.0, (self.arena_radius - 5.0).max(12.0));
            spot = Vec2::from_angle(a) * d;
            if self.players.iter().all(|p| p.is_ai || (p.pos - spot).len_sq() > 400.0) {
                break;
            }
        }
        spot
    }

    pub(crate) fn step_pickups(&mut self, dt: f32) {
        if self.pickups.is_empty() {
            return;
        }
        ECO_SCRATCH.with(|cell| {
            let mut scratch = cell.borrow_mut();
            self.fill_hunters(&mut scratch.hunters);
            let hunters_len = scratch.hunters.len();
            let fluid_follow = 1.0 - (-1.5 * dt).exp();
            let inv_digest = dt / DIGEST_SECONDS;
            let arena_r = self.arena_radius;
            let arena_r2 = arena_r * arena_r;
            let mut any_dead = false;
            scratch.rotten.clear();

            for i in 0..self.pickups.len() {
                let mut k = self.pickups[i].clone();
                if k.captor != 0 {
                    if self.swallow(k.captor, k.digest, &mut k.pos, &mut k.y, &mut k.vel, dt) {
                        k.digest += inv_digest;
                        k.active = k.digest < 1.0;
                    } else {
                        k.captor = 0;
                        k.digest = 0.0;
                    }
                    if !k.active {
                        any_dead = true;
                    }
                    self.pickups[i] = k;
                    continue;
                }
                k.ttl -= dt;
                let rots = k.kind == PickupKind::TornOrgan;
                if rots && k.ttl <= ROT_ONSET_TTL {
                    k.ttl = k.ttl.min(ROT_SECONDS);
                }
                k.active = k.ttl > 0.0;
                if !k.active {
                    any_dead = true;
                    if rots {
                        scratch.rotten.push((k.pos, k.y, k.vel));
                    }
                }
                k.vel += (self.fluid.sample(k.pos) - k.vel) * fluid_follow;
                let next_pos = k.pos + k.vel * dt;
                k.pos = if next_pos.len_sq() > arena_r2 { next_pos.clamp_len(arena_r) } else { next_pos };
                let (at, depth) = (k.pos, k.y);
                let kr = k.size() * 0.75;
                for h_idx in 0..hunters_len {
                    let h = &scratch.hunters[h_idx];
                    let lim = h.interact_r + kr;
                    if (h.com - at).len_sq() >= lim * lim || (h.y - depth).abs() >= 4.2 {
                        continue;
                    }
                    let mouths: &[f32] = if rots { &[] } else { h.mouths() };
                    let mut morsel = k.morsel();
                    let p = &mut self.players[h.index];
                    p.body.inhale(&mut morsel, mouths, dt);
                    let meeting = p.body.meet(&mut morsel, mouths);
                    p.follow_body();
                    (k.pos, k.vel) = (morsel.pos, morsel.vel);
                    if meeting == Meeting::Mouthed {
                        self.devour(h.peer, &mut k);
                        break;
                    }
                }
                self.pickups[i] = k;
            }
            if any_dead {
                self.pickups.retain(|k| k.active);
                for &(pos, y, vel) in &scratch.rotten {
                    self.spawn_flesh(pos, y, vel, ROTTEN_MEAT);
                }
            }
        });
    }

    pub(crate) fn devour(&mut self, peer: i32, k: &mut Pickup) {
        let Some(meal) = k.meal() else { return };
        k.captor = peer;
        self.events.push(SimEvent::at(EVENT_ENGULF, k.pos, k.y, peer as f32, 9.0));
        self.feed(peer, meal);
    }
}

fn flock_cached(s: &EcoScratch, i: usize, me: &Primitive) -> Vec2 {
    let is_photo = me.species == PrimitiveSpecies::Photocyte;
    let (mut apart, mut heading, mut center, mut kin) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, 0);
    let fx = me.pos.x * 0.0625;
    let fy = me.pos.y * 0.0625;
    let cx0 = fx.floor() as i32;
    let cy0 = fy.floor() as i32;
    let ox = if fx - cx0 as f32 >= 0.5 { 1 } else { -1 };
    let oy = if fy - cy0 as f32 >= 0.5 { 1 } else { -1 };
    for dy in [0, oy] {
        for dx in [0, ox] {
            let b = jostle_bucket(cx0 + dx, cy0 + dy);
            let mut cur = s.flock_heads[b];
            while cur >= 0 {
                let p_idx = cur as usize;
                cur = s.flock_next[p_idx];
                let o = s.flock_proxies[p_idx];
                if o.prim_idx == i {
                    continue;
                }
                let away = me.pos - o.pos;
                let d2 = away.len_sq();
                if d2 > 56.25 || d2 < 1e-4 || (o.y - me.y).abs() > 4.5 {
                    continue;
                }
                let personal = (me.radius + o.radius) * 1.35;
                if d2 < personal * personal {
                    let dist = d2.sqrt();
                    apart += away * ((personal - dist) * 14.0 / dist);
                }
                if !is_photo && o.species == me.species && kin < 12 {
                    heading += o.vel;
                    center += o.pos;
                    kin += 1;
                }
            }
        }
    }
    if kin == 0 || is_photo {
        return apart;
    }
    apart + heading.normalized() * 3.2 + (center * (1.0 / kin as f32) - me.pos).normalized() * 2.2
}

fn instinct(m: &Primitive, hunters: &[Hunter]) -> Vec2 {
    let mut steer = Vec2::ZERO;
    for h in hunters {
        if (h.y - m.y).abs() > 4.2 {
            continue;
        }
        let away = m.pos - h.pos;
        let d2 = away.len_sq();
        if d2 > 180.0 || d2 < 1e-12 {
            continue;
        }
        let owned = m.species == PrimitiveSpecies::PlayerClone && m.owner_peer == h.peer;
        let urge = match m.species {
            PrimitiveSpecies::Photocyte => 0.0,
            PrimitiveSpecies::Flagellate => 5.2,
            PrimitiveSpecies::Scavenger => 1.4,
            PrimitiveSpecies::Parasite => -7.0,
            PrimitiveSpecies::PlayerClone if !owned => -9.5,
            PrimitiveSpecies::PlayerClone if d2 > 45.0 => -5.5,
            PrimitiveSpecies::PlayerClone => 0.0,
        };
        if urge != 0.0 {
            steer += away * (urge / d2.sqrt());
        }
    }
    steer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::Wound;

    const DT: f32 = 1.0 / 60.0;
    const MODES: [GameMode; 4] = [GameMode::Duel, GameMode::Ffa, GameMode::Teams, GameMode::Coop];

    fn mauled(mode: GameMode) -> WorldSim {
        let mut sim = WorldSim::new(5, mode);
        sim.banish_wilds();
        sim.obstacles.clear();
        sim.fluid.calm_water = true;
        sim.add_player(1, false, 1);
        let p = &mut sim.players[0];
        (p.pos, p.heading, p.depth, p.y) = (Vec2::ZERO, 0.0, DepthLayer::Pelagic, DepthLayer::Pelagic.y_height());
        p.organs = vec![OrganSlot::new(OrganKind::Flagellum, 1, core::f32::consts::PI)];
        p.recompute_derived();
        p.regrow_body();
        p.hp = p.max_hp * 0.5;
        p.wounds.push(Wound { angle: 0.0, severity: 0.5 });
        p.body.wounds.fill(0.5);
        sim
    }

    fn at_the_mouth(sim: &WorldSim) -> (Vec2, f32) {
        let p = &sim.players[0];
        (p.body.mount_point(0.0) + p.body.mount_dir(0.0) * 0.1, p.y)
    }

    fn after_pickup(mode: GameMode, kind: PickupKind) -> (PlayerCell, PlayerCell) {
        let mut sim = mauled(mode);
        let (at, y) = at_the_mouth(&sim);
        sim.spawn_pickup(kind, OrganKind::Flagellum, at, y, Vec2::ZERO, 8.0);
        let before = sim.players[0].clone();
        sim.step_pickups(DT);
        assert_eq!(sim.pickups[0].captor, 1, "{kind:?} must be swallowed");
        (before, sim.players[0].clone())
    }

    fn after_prey(species: PrimitiveSpecies) -> (PlayerCell, PlayerCell) {
        let mut sim = mauled(GameMode::Ffa);
        let (at, _) = at_the_mouth(&sim);
        sim.primitives[0] = Primitive::spawn(species, at, DepthLayer::Pelagic, 0.44);
        let before = sim.players[0].clone();
        sim.step_primitives(DT);
        assert_eq!(sim.primitives[0].captor, 1, "{species:?} must be swallowed");
        (before, sim.players[0].clone())
    }

    fn assert_dna_only((before, after): (PlayerCell, PlayerCell), dna: f32) {
        assert_eq!(after.dna, before.dna + dna);
        assert_eq!((after.hp, after.max_hp, after.mass), (before.hp, before.max_hp, before.mass));
        assert_eq!(after.body.wounds, before.body.wounds);
        assert_eq!(after.wounds[0].severity, before.wounds[0].severity);
    }

    fn assert_heals((before, after): (PlayerCell, PlayerCell), dna: f32, regrowth: f32, mending: f32) {
        assert_eq!((after.dna, after.mass), (before.dna + dna, before.mass));
        assert!((after.hp - before.hp - before.max_hp * mending).abs() < 1e-3, "{} -> {}", before.hp, after.hp);
        assert!(after.body.wounds.iter().zip(&before.body.wounds).all(|(now, was)| (was - now - regrowth).abs() < 1e-6));
        assert!(after.wounds[0].severity < before.wounds[0].severity);
    }

    #[test]
    fn flesh_and_biomass_pay_dna_without_healing_in_every_mode() {
        for mode in MODES {
            for kind in [PickupKind::Flesh, PickupKind::Biomass] {
                assert_dna_only(after_pickup(mode, kind), 8.0);
            }
        }
    }

    #[test]
    fn a_heal_pickup_closes_craters_in_every_mode() {
        for mode in MODES {
            assert_heals(after_pickup(mode, PickupKind::Heal), 2.0, 0.16, 0.15);
        }
    }

    #[test]
    fn photocytes_and_flagellates_pay_dna_only() {
        for species in [PrimitiveSpecies::Photocyte, PrimitiveSpecies::Flagellate] {
            assert_dna_only(after_prey(species), species.nutrition());
        }
    }

    #[test]
    fn a_scavenger_heals_craters() {
        assert_heals(after_prey(PrimitiveSpecies::Scavenger), 3.0, 0.12, 0.12);
    }

    #[test]
    fn a_swallowed_parasite_carves_the_mouth_and_pays_nothing() {
        let (before, after) = after_prey(PrimitiveSpecies::Parasite);
        assert!((after.body.wound_at(0.0) - before.body.wound_at(0.0) - 0.16).abs() < 0.02, "{}", after.body.wound_at(0.0));
        assert!(after.body.wounds.iter().zip(&before.body.wounds).all(|(now, was)| now >= was));
        assert_eq!((after.dna, after.hp, after.hit_flash), (before.dna, before.hp, 0.7));
    }

    fn stung(species: PrimitiveSpecies, hp: f32, stings: usize) -> PlayerCell {
        let mut sim = mauled(GameMode::Ffa);
        sim.players[0].hp = hp;
        sim.players[0].body.wounds.fill(0.0);
        let flank = core::f32::consts::FRAC_PI_2;
        for sting in 1..=stings {
            let before = sim.players[0].hp;
            let at = sim.players[0].body.mount_point(flank);
            sim.primitives[0] = Primitive::spawn(species, at, DepthLayer::Pelagic, 0.44);
            sim.step_primitives(DT);
            let p = &sim.players[0];
            assert_eq!(sim.events.iter().filter(|e| e.kind == EVENT_PIERCE).count(), sting, "{species:?} must sting every time");
            assert!(p.hp <= before && p.hp >= LAST_BREATH.min(before), "{species:?} sting {sting}: {before} -> {}", p.hp);
        }
        sim.players[0].clone()
    }

    #[test]
    fn stings_wound_and_soften_but_never_kill() {
        for species in [PrimitiveSpecies::Parasite, PrimitiveSpecies::PlayerClone] {
            let once = stung(species, 60.0, 1);
            assert_eq!(once.hp, 60.0 - species.sting());
            assert!(once.body.max_wound() > 0.0 && once.body.max_wound() <= 0.06, "{}", once.body.max_wound());
            assert_eq!(stung(species, 60.0, 40).hp, LAST_BREATH);
            assert_eq!(stung(species, 5.0, 3).hp, 5.0);
        }
    }

    #[test]
    fn a_smashed_scavenger_drops_one_heal_and_other_prey_drops_flesh() {
        for (species, drops) in [
            (PrimitiveSpecies::Scavenger, vec![PickupKind::Heal]),
            (PrimitiveSpecies::Photocyte, vec![PickupKind::Flesh; 3]),
            (PrimitiveSpecies::Flagellate, vec![PickupKind::Flesh; 3]),
        ] {
            let mut sim = mauled(GameMode::Ffa);
            sim.rupture(&Primitive::spawn(species, Vec2::new(9.0, 0.0), DepthLayer::Pelagic, 0.7), Vec2::ZERO);
            assert_eq!(sim.pickups.iter().map(|k| k.kind).collect::<Vec<_>>(), drops);
        }
    }

    #[test]
    fn a_torn_organ_is_never_swallowed_and_rots_into_one_flesh() {
        let mut sim = mauled(GameMode::Ffa);
        let (at, y) = at_the_mouth(&sim);
        sim.spawn_pickup(PickupKind::TornOrgan, OrganKind::Spike, at, y, Vec2::ZERO, 7.0);
        let before = sim.players[0].clone();
        let mut organ = sim.pickups[0].clone();
        sim.devour(1, &mut organ);
        assert_eq!(organ.captor, 0);
        let mut last = at;
        let mut ticks = 0;
        while sim.pickups[0].kind == PickupKind::TornOrgan {
            assert_eq!(sim.pickups[0].captor, 0);
            last = sim.pickups[0].pos;
            sim.step_pickups(DT);
            ticks += 1;
        }
        assert!((ticks as f32 * DT - 5.5).abs() < 0.1, "rotted after {} s", ticks as f32 * DT);
        assert_dna_only((before, sim.players[0].clone()), 0.0);
        let [meat] = &sim.pickups[..] else { panic!("one chunk must remain, not {}", sim.pickups.len()) };
        assert_eq!((meat.kind, meat.value, meat.captor), (PickupKind::Flesh, 4.0, 0));
        assert!((meat.pos - last).len() < 0.1);
    }

    #[test]
    fn an_organ_rots_into_flesh_even_when_the_pond_is_full() {
        let mut sim = mauled(GameMode::Ffa);
        while sim.spawn_pickup(PickupKind::TornOrgan, OrganKind::Spike, Vec2::new(20.0, 0.0), 0.0, Vec2::ZERO, 7.0).is_some() {}
        let full = sim.pickups.len();
        sim.pickups.iter_mut().for_each(|k| k.ttl = DT * 0.5);
        sim.step_pickups(DT);
        assert_eq!(sim.pickups.iter().filter(|k| k.kind == PickupKind::Flesh).count(), full);
    }

    #[test]
    fn restocked_wildlife_and_food_share_one_layer() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.primitives.iter_mut().for_each(|m| m.active = false);
        sim.pickups.clear();
        (0..POPULATION).for_each(|_| sim.replenish());
        let spawned: Vec<_> = sim.primitives.iter().filter(|m| m.active).collect();
        assert_eq!(spawned.len(), POPULATION);
        assert!(spawned.iter().all(|m| m.target_depth == DepthLayer::Pelagic && m.y == DepthLayer::Pelagic.y_height()));
        assert_eq!(sim.pickups.len(), LARDER);
        assert!(sim.pickups.iter().all(|k| k.y == DepthLayer::Pelagic.y_height()));
    }

    #[test]
    fn wildlife_stays_in_the_pond_while_the_puddle_dries() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.phase = MatchPhase::DryingPuddle;
        (0..600).for_each(|_| sim.step_primitives(DT));
        assert!(sim.primitives.iter().any(|m| m.active));
        assert!(sim.primitives.iter().filter(|m| m.active).all(|m| m.y == DepthLayer::Pelagic.y_height()));
    }
}
