use crate::morsel::{self, Meeting, Morsel};
use crate::types::*;
use crate::world::*;

const DIGEST_SECONDS: f32 = 2.8;
const POPULATION: usize = 75;
const LARDER: usize = 24;
const NIBBLE_SECONDS: f32 = 0.24;
const NIBBLE_SHRINK: f32 = 0.80;
const STING_SECONDS: f32 = 1.3;
const GROWTH: f32 = 1.6;
const REGROWTH_PER_NUTRITION: f32 = 0.035;

struct Hunter {
    index: usize,
    peer: i32,
    pos: Vec2,
    y: f32,
    gape: f32,
    mouths: Vec<f32>,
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
            Self::Photocyte => 5.0,
            Self::Flagellate => 9.0,
            Self::Scavenger => 16.0,
            Self::Parasite => 8.0,
            Self::PlayerClone => 10.0,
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
    fn morsel(&self) -> Morsel {
        let radius = self.radius * self.species.plumpness();
        Morsel { pos: self.pos, vel: self.vel, radius, mass: radius * radius * 0.45, slips_past_blades: false }
    }
}

impl Pickup {
    pub(crate) fn size(&self) -> f32 {
        match self.kind {
            PickupKind::Biomass => 0.26 + 0.012 * self.value.min(20.0),
            PickupKind::TornOrgan => 0.62,
            PickupKind::Flesh => 0.17 + 0.030 * self.value.min(10.0),
        }
    }

    fn morsel(&self) -> Morsel {
        Morsel { pos: self.pos, vel: self.vel, radius: self.size() * 0.75, mass: 0.08, slips_past_blades: true }
    }
}

impl PlayerCell {
    fn mouths(&self) -> Vec<f32> {
        let jaws = self.organs.iter().filter(|o| o.kind == OrganKind::Mandible).map(|o| o.angle_offset);
        core::iter::once(0.0).chain(jaws).collect()
    }

    pub(crate) fn follow_body(&mut self) {
        self.vel = self.body.vel;
        self.ang_vel = self.body.spin;
    }
}

impl WorldSim {
    fn hunters(&self) -> Vec<Hunter> {
        self.turns()
            .into_iter()
            .map(|index| (index, &self.players[index]))
            .filter(|(_, p)| p.alive)
            .map(|(index, p)| Hunter {
                index,
                peer: p.peer_id,
                pos: p.pos,
                y: p.y,
                gape: p.gape(),
                mouths: p.mouths(),
            })
            .collect()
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

    fn feed(&mut self, peer: i32, nutrition: f32, growth: f32) {
        if let Some(p) = self.players.iter_mut().find(|p| p.peer_id == peer && p.alive) {
            p.dna += nutrition;
            if self.mode == GameMode::Duel {
                return;
            }
            if p.boss.is_none() {
                p.mass = (p.mass + growth * GROWTH).min(MAX_MASS);
                p.recompute_derived();
            }
            let healing = if p.aggro_timer > 0.0 { 0.15 } else { 0.6 };
            p.mend(nutrition * healing);
            p.body.heal(nutrition * REGROWTH_PER_NUTRITION);
        }
    }

    pub(crate) fn step_primitives(&mut self, dt: f32) {
        self.jostle_morsels();
        self.spatial.clear(self.primitives.len());
        for (i, m) in self.primitives.iter().enumerate() {
            if m.active && m.captor == 0 {
                self.spatial.insert(i, m.pos);
            }
        }
        let hunters = self.hunters();

        for i in 0..self.primitives.len() {
            if !self.primitives[i].active {
                continue;
            }
            let mut m = self.primitives[i].clone();
            if m.captor != 0 {
                if self.swallow(m.captor, m.digest, &mut m.pos, &mut m.y, &mut m.vel, dt) {
                    m.digest += dt / DIGEST_SECONDS;
                    m.active = m.digest < 1.0;
                } else {
                    m.captor = 0;
                    m.digest = 0.0;
                }
                self.primitives[i] = m;
                continue;
            }

            let mut steer = self.flock(i) + instinct(&m, &hunters);
            m.stun = (m.stun - dt).max(0.0);
            m.chewed = (m.chewed - dt).max(0.0);
            m.phase += dt * (2.5 + m.species.top_speed() * 0.45);
            steer += Vec2::from_angle(m.phase * 0.35 + i as f32) * 1.5;
            if m.pos.len() > self.arena_radius - 3.0 {
                steer += -m.pos.normalized() * 12.0;
            }

            let (push, top) = (m.species.acceleration(), m.species.top_speed());
            let effort = if m.stun > 0.0 { 0.0 } else { 1.0 };
            let want = steer.clamp_len(push);
            let nose = Vec2::from_angle(m.heading);
            let thrust = if m.species == PrimitiveSpecies::Photocyte { want } else { nose * want.dot(nose).max(want.len() * 0.12) };
            let slip = m.vel - self.fluid.sample(m.pos);
            m.vel += (thrust * effort - slip * (push / top)) * dt;
            m.pos = (m.pos + m.vel * dt).clamp_len(self.arena_radius);

            let heading_error = wrap_angle(want.angle() - m.heading);
            m.spin += (heading_error * m.species.turn_rate() * effort - m.spin * 9.0) * dt;
            m.heading = wrap_angle(m.heading + m.spin * dt);

            let layer = if self.phase == MatchPhase::DryingPuddle { DepthLayer::Surface } else { m.target_depth };
            m.y += (layer.y_height() - m.y) * (dt * 1.2).min(1.0);

            let depth = m.y;
            for h in hunters.iter().filter(|h| (h.y - depth).abs() < 4.2) {
                self.encounter(h, &mut m, dt);
                if m.captor != 0 || !m.active {
                    break;
                }
            }
            self.primitives[i] = m;
        }

        if self.wilds_enabled && self.tick % 20 == 0 {
            self.replenish();
        }
    }

    fn encounter(&mut self, h: &Hunter, m: &mut Primitive, dt: f32) {
        let hostile = m.species == PrimitiveSpecies::PlayerClone && m.owner_peer != h.peer || m.species == PrimitiveSpecies::Parasite;
        let kin = m.species == PrimitiveSpecies::PlayerClone && !hostile;
        let mouths: &[f32] = if kin { &[] } else { &h.mouths };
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
                p.hp -= m.species.sting();
                p.hit_flash = 0.8;
                p.body.wound(mount, 0.35);
                let out = p.body.mount_dir(mount).angle();
                self.events.push(SimEvent::at(EVENT_PIERCE, m.pos, m.y, m.species.sting(), out));
            }
            Meeting::Stabbed { .. } | Meeting::Shoved { .. } => {}
        }
    }

    pub(crate) fn engulf(&mut self, peer: i32, m: &mut Primitive) {
        m.captor = peer;
        self.feed(peer, m.species.nutrition(), 0.07);
        self.events.push(SimEvent::at(EVENT_ENGULF, m.pos, m.y, peer as f32, m.species as u8 as f32));
    }

    pub(crate) fn nibble(&mut self, peer: i32, m: &mut Primitive) {
        m.chewed = NIBBLE_SECONDS;
        m.stun = NIBBLE_SECONDS * 2.0;
        m.radius *= NIBBLE_SHRINK;
        let value = m.species.nutrition() * 0.3;
        if let Some(bite) = self.spawn_flesh(m.pos, m.y, m.vel, value) {
            bite.captor = peer;
        }
        self.feed(peer, value, 0.02);
        self.events.push(SimEvent::at(EVENT_BITE, m.pos, m.y, peer as f32, m.species as u8 as f32));
    }

    pub(crate) fn rupture(&mut self, m: &Primitive, carried: Vec2) {
        self.events.push(SimEvent::at(EVENT_RUPTURE, m.pos, m.y, m.radius, m.species as u8 as f32));
        self.fluid.push(m.pos, carried * 0.05);
        for k in 0..3 {
            let out = Vec2::from_angle(k as f32 * 2.1 + m.phase);
            self.spawn_flesh(m.pos + out * (m.radius * 0.4), m.y, carried + out * 2.2, m.species.nutrition() * 0.45);
        }
    }

    pub(crate) fn spawn_flesh(&mut self, pos: Vec2, y: f32, vel: Vec2, value: f32) -> Option<&mut Pickup> {
        self.spawn_pickup(PickupKind::Flesh, OrganKind::Flagellum, pos, y, vel, value)
    }

    fn jostle_morsels(&mut self) {
        let free_prey: Vec<usize> = (0..self.primitives.len()).filter(|&i| self.primitives[i].active && self.primitives[i].captor == 0).collect();
        let free_food: Vec<usize> = (0..self.pickups.len()).filter(|&i| self.pickups[i].captor == 0).collect();
        let mut morsels: Vec<Morsel> = free_prey
            .iter()
            .map(|&i| self.primitives[i].morsel())
            .chain(free_food.iter().map(|&i| self.pickups[i].morsel()))
            .collect();
        let heights: Vec<f32> =
            free_prey.iter().map(|&i| self.primitives[i].y).chain(free_food.iter().map(|&i| self.pickups[i].y)).collect();
        morsel::jostle(&mut morsels.iter_mut().collect::<Vec<_>>(), &heights);
        for (&i, m) in free_prey.iter().zip(&morsels) {
            (self.primitives[i].pos, self.primitives[i].vel) = (m.pos, m.vel);
        }
        for (&i, m) in free_food.iter().zip(&morsels[free_prey.len()..]) {
            (self.pickups[i].pos, self.pickups[i].vel) = (m.pos, m.vel);
        }
    }

    pub(crate) fn clear_morsels_from(&mut self, player: usize) {
        let p = &mut self.players[player];
        let near = |y: f32| (y - p.y).abs() < 4.2;
        for m in self.primitives.iter_mut().filter(|m| m.active && m.captor == 0 && near(m.y)) {
            let mut morsel = m.morsel();
            p.body.meet(&mut morsel, &[]);
            m.pos = morsel.pos;
        }
        for k in self.pickups.iter_mut().filter(|k| k.captor == 0 && near(k.y)) {
            let mut morsel = k.morsel();
            p.body.meet(&mut morsel, &[]);
            k.pos = morsel.pos;
        }
    }

    fn flock(&self, i: usize) -> Vec2 {
        let me = &self.primitives[i];
        let (mut apart, mut heading, mut center, mut kin) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, 0);
        self.spatial.query(me.pos, 7.5, |j| {
            let o = &self.primitives[j];
            if i == j || kin >= 12 || !o.active || (o.y - me.y).abs() > 4.5 {
                return;
            }
            let away = me.pos - o.pos;
            let dist = away.len();
            if dist > 7.5 || dist < 0.01 {
                return;
            }
            let personal = (me.radius + o.radius) * 1.35;
            if dist < personal {
                apart += away * ((personal - dist) * 14.0 / dist);
            }
            if o.species == me.species {
                heading += o.vel;
                center += o.pos;
                kin += 1;
            }
        });
        if kin == 0 || me.species == PrimitiveSpecies::Photocyte {
            return apart;
        }
        apart + heading.normalized() * 3.2 + (center * (1.0 / kin as f32) - me.pos).normalized() * 2.2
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
            let depth = DepthLayer::from_u8(self.rng.usize(3) as u8);
            let size = species.size(&mut self.rng);
            self.primitives[slot] = Primitive::spawn(species, pos, depth, size);
        }
        if self.pickups.len() < LARDER {
            let pos = self.secluded_spot();
            let depth = DepthLayer::from_u8(self.rng.usize(3) as u8);
            self.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, pos, depth.y_height(), Vec2::ZERO, 12.0);
        }
    }

    fn secluded_spot(&mut self) -> Vec2 {
        let mut spot = Vec2::ZERO;
        for _ in 0..8 {
            let a = self.rng.range(0.0, core::f32::consts::TAU);
            let d = self.rng.range(8.0, (self.arena_radius - 5.0).max(12.0));
            spot = Vec2::from_angle(a) * d;
            if self.players.iter().all(|p| p.is_ai || (p.pos - spot).len() > 20.0) {
                break;
            }
        }
        spot
    }

    pub(crate) fn step_pickups(&mut self, dt: f32) {
        let hunters = self.hunters();
        for i in 0..self.pickups.len() {
            let mut k = self.pickups[i].clone();
            if k.captor != 0 {
                if self.swallow(k.captor, k.digest, &mut k.pos, &mut k.y, &mut k.vel, dt) {
                    k.digest += dt / DIGEST_SECONDS;
                    k.active = k.digest < 1.0;
                } else {
                    k.captor = 0;
                    k.digest = 0.0;
                }
                self.pickups[i] = k;
                continue;
            }
            k.ttl -= dt;
            k.active = k.ttl > 0.0;
            k.vel += (self.fluid.sample(k.pos) - k.vel) * (1.0 - (-1.5 * dt).exp());
            k.pos = (k.pos + k.vel * dt).clamp_len(self.arena_radius);
            let (at, depth) = (k.pos, k.y);
            for h in hunters.iter().filter(|h| (h.y - depth).abs() < 4.2 && (h.pos - at).len_sq() < 200.0) {
                let mut morsel = k.morsel();
                let p = &mut self.players[h.index];
                p.body.inhale(&mut morsel, &h.mouths, dt);
                let meeting = p.body.meet(&mut morsel, &h.mouths);
                p.follow_body();
                (k.pos, k.vel) = (morsel.pos, morsel.vel);
                if meeting == Meeting::Mouthed {
                    self.devour(h.peer, &mut k);
                    break;
                }
            }
            self.pickups[i] = k;
        }
        self.pickups.retain(|k| k.active);
    }

    pub(crate) fn devour(&mut self, peer: i32, k: &mut Pickup) {
        k.captor = peer;
        self.events.push(SimEvent::at(EVENT_ENGULF, k.pos, k.y, peer as f32, 9.0));
        self.feed(k.captor, k.value, if k.kind == PickupKind::Flesh { 0.03 } else { 0.14 });
    }
}

fn instinct(m: &Primitive, hunters: &[Hunter]) -> Vec2 {
    let mut steer = Vec2::ZERO;
    for h in hunters {
        let away = m.pos - h.pos;
        if (h.y - m.y).abs() > 4.2 || away.len_sq() > 180.0 {
            continue;
        }
        let owned = m.species == PrimitiveSpecies::PlayerClone && m.owner_peer == h.peer;
        let urge = match m.species {
            PrimitiveSpecies::Photocyte => 0.0,
            PrimitiveSpecies::Flagellate => 5.2,
            PrimitiveSpecies::Scavenger => 1.4,
            PrimitiveSpecies::Parasite => -7.0,
            PrimitiveSpecies::PlayerClone if !owned => -9.5,
            PrimitiveSpecies::PlayerClone if away.len_sq() > 45.0 => -5.5,
            PrimitiveSpecies::PlayerClone => 0.0,
        };
        steer += away.normalized() * urge;
    }
    steer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hit::Wound;

    const FLESH_VALUE: f32 = 8.0;

    fn mauled_then_fed(mode: GameMode) -> (PlayerCell, PlayerCell) {
        let mut sim = WorldSim::new(5, mode);
        sim.add_player(1, false, 1);
        let p = &mut sim.players[0];
        p.hp = p.max_hp * 0.5;
        p.wounds.push(Wound { angle: 0.0, severity: 0.5 });
        p.body.wounds.fill(0.5);
        let before = p.clone();
        let mut flesh = sim.spawn_flesh(before.pos, before.y, Vec2::ZERO, FLESH_VALUE).unwrap().clone();
        sim.devour(1, &mut flesh);
        assert_eq!(flesh.captor, 1);
        (before, sim.players[0].clone())
    }

    #[test]
    fn flesh_in_a_duel_pays_dna_without_healing() {
        let (before, after) = mauled_then_fed(GameMode::Duel);
        assert_eq!(after.dna, before.dna + FLESH_VALUE);
        assert_eq!((after.hp, after.max_hp, after.mass), (before.hp, before.max_hp, before.mass));
        assert_eq!(after.body.wounds, before.body.wounds);
        assert_eq!(after.wounds[0].severity, before.wounds[0].severity);
    }

    #[test]
    fn flesh_outside_duels_pays_dna_and_heals() {
        for mode in [GameMode::Ffa, GameMode::Teams, GameMode::Coop] {
            let (before, after) = mauled_then_fed(mode);
            assert_eq!(after.dna, before.dna + FLESH_VALUE);
            assert!(after.mass > before.mass && after.max_hp > before.max_hp);
            assert!(after.hp / after.max_hp > before.hp / before.max_hp);
            assert!(after.wounds[0].severity < before.wounds[0].severity);
            assert!(after.body.wounds.iter().all(|&depth| depth == 0.5 - FLESH_VALUE * REGROWTH_PER_NUTRITION));
        }
    }
}
