use crate::morsel::{self, Meeting, Morsel};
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

enum Meal {
    Protein(f32),
    Remedy { dna: f32, regrowth: f32, mending: f32 },
    Poison { wound: f32 },
}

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
            Self::Scavenger => 3.0,
            Self::Parasite => 8.0,
            Self::PlayerClone => 10.0,
        }
    }

    fn meal(self, share: f32) -> Meal {
        let dna = self.nutrition() * share;
        match self {
            Self::Photocyte | Self::Flagellate | Self::PlayerClone => Meal::Protein(dna),
            Self::Scavenger => Meal::Remedy { dna, regrowth: 0.26 * share, mending: 0.22 * share },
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
            PickupKind::Heal => 0.34,
        }
    }

    fn meal(&self) -> Option<Meal> {
        match self.kind {
            PickupKind::Biomass | PickupKind::Flesh => Some(Meal::Protein(self.value)),
            PickupKind::Heal => Some(Meal::Remedy { dna: REMEDY_DNA, regrowth: 0.28, mending: 0.25 }),
            PickupKind::TornOrgan => None,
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

            m.y += (m.target_depth.y_height() - m.y) * (dt * 1.2).min(1.0);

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
            let rots = k.kind == PickupKind::TornOrgan;
            if rots && k.ttl <= ROT_ONSET_TTL {
                k.ttl = k.ttl.min(ROT_SECONDS);
            }
            k.active = k.ttl > 0.0;
            k.vel += (self.fluid.sample(k.pos) - k.vel) * (1.0 - (-1.5 * dt).exp());
            k.pos = (k.pos + k.vel * dt).clamp_len(self.arena_radius);
            let (at, depth) = (k.pos, k.y);
            for h in hunters.iter().filter(|h| (h.y - depth).abs() < 4.2 && (h.pos - at).len_sq() < 200.0) {
                let mouths: &[f32] = if rots { &[] } else { &h.mouths };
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
        let rotten: Vec<Pickup> = self.pickups.extract_if(.., |k| !k.active && k.kind == PickupKind::TornOrgan).collect();
        self.pickups.retain(|k| k.active);
        for k in rotten {
            self.spawn_flesh(k.pos, k.y, k.vel, ROTTEN_MEAT);
        }
    }

    pub(crate) fn devour(&mut self, peer: i32, k: &mut Pickup) {
        let Some(meal) = k.meal() else { return };
        k.captor = peer;
        self.events.push(SimEvent::at(EVENT_ENGULF, k.pos, k.y, peer as f32, 9.0));
        self.feed(peer, meal);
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
            assert_heals(after_pickup(mode, PickupKind::Heal), 2.0, 0.28, 0.25);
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
        assert_heals(after_prey(PrimitiveSpecies::Scavenger), 3.0, 0.26, 0.22);
    }

    #[test]
    fn a_swallowed_parasite_carves_the_mouth_and_pays_nothing() {
        let (before, after) = after_prey(PrimitiveSpecies::Parasite);
        assert!((after.body.wound_at(0.0) - before.body.wound_at(0.0) - 0.16).abs() < 0.02, "{}", after.body.wound_at(0.0));
        assert!(after.body.wounds.iter().zip(&before.body.wounds).all(|(now, was)| now >= was));
        assert_eq!((after.dna, after.hp, after.hit_flash), (before.dna, before.hp, 0.7));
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
