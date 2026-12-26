use crate::body::{Node, NODES, TAIL_POINTS};
use crate::combat::{Dart, Wave, WaveKind};
use crate::genome::Mutation;
use crate::hit::Wound;
use crate::terrain::{Obstacle, ObstacleKind};
use crate::tongue::{Grip, Tongue};
use crate::types::*;
use crate::wilds::BossKind;
use crate::world::*;

const OFFSET_SCALE: f32 = 1024.0;
const SPEED_SCALE: f32 = 256.0;
const PLACE_SCALE: f32 = 256.0;
const NOTHING: u8 = 255;

impl WorldSim {
    pub fn encode_network_snapshot(&self) -> Vec<u8> {
        let mut w = Writer(Vec::with_capacity(4096));
        w.raw(&self.tick.to_le_bytes());
        w.f32(self.time);
        w.u8(self.phase as u8);
        w.f32(self.arena_radius);
        w.i32(self.winner_peer);

        w.u8(self.players.len() as u8);
        for p in &self.players {
            w.i32(p.peer_id);
            w.u8(p.is_ai as u8);
            w.u8(p.team);
            w.u8(p.alive as u8);
            w.vec2(p.pos);
            w.f32(p.y);
            w.f32(p.rise);
            w.u8(p.depth as u8);
            for v in [p.mass, p.hp, p.max_hp, p.energy, p.max_energy, p.dna, p.shore_progress, p.hit_flash, p.stun] {
                w.f32(v);
            }
            w.u8(p.cocoon_active as u8);
            w.quantized(p.body.stretch, 8192.0);
            w.f32(p.depth_cooldown);
            w.u8(p.last_dive as u8);
            w.u8(p.boss.map_or(NOTHING, |b| b as u8));
            w.u8(p.hidden as u8);
            for v in [p.tongue_cooldown, p.parry, p.parry_cooldown, p.inhale, p.surge, p.riposte, p.ambush, p.venom, p.dash_cooldown, p.genome.offer_timer] {
                w.quantized(v, 256.0);
            }
            w.raw(&p.thrusters.to_le_bytes());
            w.u8(p.genome.offer.map_or(NOTHING, |m| m as u8));
            w.u8(p.genome.sale.map_or(NOTHING, |k| k as u8));
            w.u8(p.genome.mutations.len() as u8);
            p.genome.mutations.iter().for_each(|m| w.u8(*m as u8));
            w.u8(p.tongues.len() as u8);
            for t in &p.tongues {
                w.f32(t.mount);
                w.u8(t.level);
                w.vec2(t.tip);
                w.u8(matches!(t.grip, Grip::Returning) as u8);
            }
            w.quantized(p.input.move_x, 127.0);
            w.quantized(p.input.move_z, 127.0);
            w.u8(p.input.jet as u8);
            w.u8(p.organs.len() as u8);
            for o in &p.organs {
                w.u8(o.kind as u8);
                w.u8(o.level);
                w.f32(o.angle_offset);
                w.f32(o.hp);
                w.u8((o.used * 255.0) as u8);
            }
            for l in &p.limbs {
                w.vec2(l.tip);
                w.vec2(l.vel);
            }
            p.body.wounds.iter().chain(&p.body.cracks).for_each(|v| w.u8((v * 255.0).round() as u8));
            w.u8(p.wounds.len() as u8);
            for wound in &p.wounds {
                w.quantized(wound.angle, 8192.0);
                w.quantized(wound.severity, 8192.0);
            }
            w.node(&p.body.core, p.pos);
            p.body.nodes.iter().for_each(|n| w.node(n, p.pos));
            w.u8(p.body.tails.len() as u8);
            for tail in &p.body.tails {
                w.f32(tail.phase);
                tail.points.iter().for_each(|n| w.node(n, p.pos));
            }
        }

        let living: Vec<_> = self.primitives.iter().enumerate().filter(|(_, m)| m.active).collect();
        w.u16(living.len() as u16);
        for (i, m) in living {
            w.u16(i as u16);
            w.u8(m.species as u8);
            w.i32(m.owner_peer);
            w.place(m.pos, m.y, m.vel);
            w.quantized(m.heading, 8192.0);
            w.quantized(m.radius, 8192.0);
            w.i32(m.captor);
            w.quantized(m.digest, 8192.0);
        }

        w.u8(self.pickups.len() as u8);
        for k in &self.pickups {
            w.u8(k.kind as u8);
            w.u8(k.organ_kind as u8);
            w.quantized(k.value, 256.0);
            w.place(k.pos, k.y, k.vel);
            w.i32(k.captor);
            w.quantized(k.digest, 8192.0);
        }

        w.u16(self.bombs.len() as u16);
        for b in &self.bombs {
            w.i32(b.owner_peer);
            w.place(b.pos, b.y, b.vel);
            w.quantized(b.radius, 4096.0);
            w.quantized(b.ttl, 4096.0);
        }

        w.u8(self.arcs.len() as u8);
        for a in &self.arcs {
            a.from.into_iter().chain(a.to).for_each(|v| w.f32(v));
            w.f32(a.intensity);
        }

        w.u8(self.darts.len() as u8);
        for d in &self.darts {
            w.i32(d.owner_peer);
            w.place(d.pos, d.y, d.vel);
            w.u8(d.charged as u8);
        }
        w.u8(self.waves.len() as u8);
        for v in &self.waves {
            w.u8(v.kind as u8);
            w.place(v.pos, v.y, Vec2::ZERO);
            w.quantized(v.reach, 256.0);
            w.quantized(v.age, 8192.0);
        }
        w.u8(self.obstacles.len() as u8);
        for o in &self.obstacles {
            w.u8(o.kind as u8);
            w.place(o.pos, o.y, o.vel);
            w.quantized(o.angle, 8192.0);
            w.quantized(o.radius, 4096.0);
            w.f32(o.seed);
        }
        w.0
    }

    pub fn apply_network_snapshot(&mut self, data: &[u8]) -> bool {
        self.read_snapshot(&mut Reader(data)).is_some()
    }

    fn read_snapshot(&mut self, r: &mut Reader) -> Option<()> {
        self.tick = u64::from_le_bytes(r.raw()?);
        self.time = r.f32()?;
        self.phase = match r.u8()? {
            0 => MatchPhase::PlanktonRush,
            1 => MatchPhase::Escalation,
            2 => MatchPhase::DryingPuddle,
            _ => MatchPhase::Finished,
        };
        self.arena_radius = r.f32()?;
        self.winner_peer = r.i32()?;

        let mut present = Vec::new();
        for _ in 0..r.u8()? {
            let peer = r.i32()?;
            let (is_ai, team) = (r.u8()? != 0, r.u8()?);
            present.push(peer);
            let slot = match self.players.iter().position(|p| p.peer_id == peer) {
                Some(slot) => slot,
                None => {
                    self.players.push(PlayerCell::new(peer, is_ai, team, Vec2::ZERO, DepthLayer::Pelagic));
                    self.players.len() - 1
                }
            };
            self.players[slot].read_from(r)?;
        }
        self.players.retain(|p| present.contains(&p.peer_id));

        self.primitives.iter_mut().for_each(|m| m.active = false);
        for _ in 0..r.u16()? {
            let m = self.primitives.get_mut(r.u16()? as usize)?;
            let species = PrimitiveSpecies::from_u8(r.u8()?);
            let owner = r.i32()?;
            let (pos, y, vel) = r.place()?;
            let phase = m.phase;
            *m = Primitive::spawn(species, pos, DepthLayer::Pelagic, 1.0);
            m.owner_peer = owner;
            m.y = y;
            m.vel = vel;
            m.phase = phase;
            m.heading = r.quantized(8192.0)?;
            m.radius = r.quantized(8192.0)?;
            m.captor = r.i32()?;
            m.digest = r.quantized(8192.0)?;
        }

        self.pickups.clear();
        for _ in 0..r.u8()? {
            let kind = PickupKind::from_u8(r.u8()?);
            let organ = OrganKind::from_u8(r.u8()?);
            let value = r.quantized(256.0)?;
            let (pos, y, vel) = r.place()?;
            let (captor, digest) = (r.i32()?, r.quantized(8192.0)?);
            let k = self.spawn_pickup(kind, organ, pos, y, vel, value)?;
            k.captor = captor;
            k.digest = digest;
        }

        self.bombs.clear();
        for _ in 0..r.u16()? {
            let owner_peer = r.i32()?;
            let (pos, y, vel) = r.place()?;
            let radius = r.quantized(4096.0)?;
            let ttl = r.quantized(4096.0)?;
            self.bombs.push(SporeBomb { active: true, owner_peer, pos, y, vel, radius, max_radius: radius, damage: 0.0, ttl, max_ttl: 5.2 });
        }

        self.arcs.clear();
        for _ in 0..r.u8()? {
            let from = [r.f32()?, r.f32()?, r.f32()?];
            let to = [r.f32()?, r.f32()?, r.f32()?];
            self.arcs.push(ElectricArc { from, to, drift: Vec2::ZERO, intensity: r.f32()?, ttl: 0.1 });
        }

        self.darts.clear();
        for _ in 0..r.u8()? {
            let owner_peer = r.i32()?;
            let (pos, y, vel) = r.place()?;
            self.darts.push(Dart { owner_peer, pos, y, vel, ttl: 1.0, damage: 0.0, charged: r.u8()? != 0, homing: false, payload: None });
        }
        self.waves.clear();
        for _ in 0..r.u8()? {
            let kind = *WaveKind::ALL.get(r.u8()? as usize)?;
            let (pos, y, _) = r.place()?;
            self.waves.push(Wave { kind, pos, y, reach: r.quantized(256.0)?, age: r.quantized(8192.0)? });
        }
        self.obstacles.clear();
        for _ in 0..r.u8()? {
            let kind = *ObstacleKind::ALL.get(r.u8()? as usize)?;
            let (pos, y, vel) = r.place()?;
            let (angle, radius, seed) = (r.quantized(8192.0)?, r.quantized(4096.0)?, r.f32()?);
            self.obstacles.push(Obstacle { vel, angle, ..Obstacle::new(kind, pos, y, radius, seed) });
        }
        Some(())
    }
}

impl PlayerCell {
    fn read_from(&mut self, r: &mut Reader) -> Option<()> {
        self.alive = r.u8()? != 0;
        self.pos = r.vec2()?;
        self.y = r.f32()?;
        self.rise = r.f32()?;
        self.depth = DepthLayer::from_u8(r.u8()?);
        let mass = r.f32()?;
        let (hp, max_hp, energy, max_energy) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
        self.dna = r.f32()?;
        self.shore_progress = r.f32()?;
        self.hit_flash = r.f32()?;
        self.stun = r.f32()?;
        self.cocoon_active = r.u8()? != 0;
        self.body.stretch = r.quantized(8192.0)?;
        self.depth_cooldown = r.f32()?;
        self.last_dive = r.u8()? as i8;
        self.boss = BossKind::ALL.get(r.u8()? as usize).copied();
        self.hidden = r.u8()? != 0;
        for v in [
            &mut self.tongue_cooldown,
            &mut self.parry,
            &mut self.parry_cooldown,
            &mut self.inhale,
            &mut self.surge,
            &mut self.riposte,
            &mut self.ambush,
            &mut self.venom,
            &mut self.dash_cooldown,
            &mut self.genome.offer_timer,
        ] {
            *v = r.quantized(256.0)?;
        }
        self.thrusters = r.u16()?;
        self.genome.offer = Mutation::ALL.get(r.u8()? as usize).copied();
        self.genome.sale = OrganKind::ALL.get(r.u8()? as usize).copied();
        self.genome.mutations.clear();
        for _ in 0..r.u8()? {
            self.genome.mutations.push(*Mutation::ALL.get(r.u8()? as usize)?);
        }
        self.tongues.clear();
        for _ in 0..r.u8()? {
            let (mount, level, tip) = (r.f32()?, r.u8()?, r.vec2()?);
            let grip = if r.u8()? != 0 { Grip::Returning } else { Grip::Flying };
            self.tongues.push(Tongue { mount, level, tip, vel: Vec2::ZERO, grip, length: 0.0, age: 0.0 });
        }
        self.input.move_x = r.quantized(127.0)?;
        self.input.move_z = r.quantized(127.0)?;
        self.input.jet = r.u8()? != 0;
        self.organs.clear();
        for _ in 0..r.u8()? {
            let mut organ = OrganSlot::new(OrganKind::from_u8(r.u8()?), r.u8()?, r.f32()?);
            organ.hp = r.f32()?;
            organ.used = r.u8()? as f32 / 255.0;
            self.organs.push(organ);
        }
        self.sync_limbs();
        for l in &mut self.limbs {
            l.tip = r.vec2()?;
            l.vel = r.vec2()?;
        }
        for mark in self.body.wounds.iter_mut().chain(&mut self.body.cracks) {
            *mark = r.u8()? as f32 / 255.0;
        }
        self.wounds.clear();
        for _ in 0..r.u8()? {
            self.wounds.push(Wound { angle: r.quantized(8192.0)?, severity: r.quantized(8192.0)? });
        }
        self.mass = mass;
        self.refit_body();
        (self.hp, self.max_hp, self.energy, self.max_energy) = (hp, max_hp, energy, max_energy);

        let origin = self.pos;
        r.node(&mut self.body.core, origin)?;
        for i in 0..NODES {
            r.node(&mut self.body.nodes[i], origin)?;
        }
        for i in 0..r.u8()? as usize {
            let tail = self.body.tails.get_mut(i)?;
            tail.phase = r.f32()?;
            for k in 0..TAIL_POINTS {
                r.node(&mut tail.points[k], origin)?;
            }
        }
        self.body.measure();
        self.pos = self.body.com;
        self.vel = self.body.vel;
        self.heading = self.body.angle;
        self.ang_vel = self.body.spin;
        Some(())
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.raw(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.raw(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.raw(&v.to_le_bytes());
    }
    fn vec2(&mut self, v: Vec2) {
        self.f32(v.x);
        self.f32(v.y);
    }
    fn quantized(&mut self, v: f32, scale: f32) {
        self.raw(&((v * scale).round() as i16).to_le_bytes());
    }
    fn place(&mut self, pos: Vec2, y: f32, vel: Vec2) {
        for v in [pos.x, pos.y, y] {
            self.quantized(v, PLACE_SCALE);
        }
        self.quantized(vel.x, SPEED_SCALE);
        self.quantized(vel.y, SPEED_SCALE);
    }
    fn node(&mut self, n: &Node, origin: Vec2) {
        let offset = n.pos - origin;
        self.quantized(offset.x, OFFSET_SCALE);
        self.quantized(offset.y, OFFSET_SCALE);
        self.quantized(n.vel.x, SPEED_SCALE);
        self.quantized(n.vel.y, SPEED_SCALE);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn raw<const K: usize>(&mut self) -> Option<[u8; K]> {
        let (head, rest) = self.0.split_first_chunk::<K>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.raw::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.raw().map(u16::from_le_bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.raw().map(i32::from_le_bytes)
    }
    fn f32(&mut self) -> Option<f32> {
        self.raw().map(f32::from_le_bytes)
    }
    fn vec2(&mut self) -> Option<Vec2> {
        Some(Vec2::new(self.f32()?, self.f32()?))
    }
    fn quantized(&mut self, scale: f32) -> Option<f32> {
        Some(i16::from_le_bytes(self.raw()?) as f32 / scale)
    }
    fn place(&mut self) -> Option<(Vec2, f32, Vec2)> {
        let (x, z, y) = (self.quantized(PLACE_SCALE)?, self.quantized(PLACE_SCALE)?, self.quantized(PLACE_SCALE)?);
        Some((Vec2::new(x, z), y, Vec2::new(self.quantized(SPEED_SCALE)?, self.quantized(SPEED_SCALE)?)))
    }
    fn node(&mut self, n: &mut Node, origin: Vec2) -> Option<()> {
        n.pos = origin + Vec2::new(self.quantized(OFFSET_SCALE)?, self.quantized(OFFSET_SCALE)?);
        n.vel = Vec2::new(self.quantized(SPEED_SCALE)?, self.quantized(SPEED_SCALE)?);
        Some(())
    }
}
