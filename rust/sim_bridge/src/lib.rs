use godot::prelude::*;
use sim_core::*;

struct PrimordialExtension;

#[gdextension]
unsafe impl ExtensionLibrary for PrimordialExtension {}

#[derive(GodotClass)]
#[class(base=Node)]
pub struct PrimordialSim {
    base: Base<Node>,
    world: WorldSim,
    motes: MoteField,
    debris: DebrisField,
    instances: Vec<f32>,
    plume: Vec<u8>,
    fluid_bytes: PackedByteArray,
    fluid_zeroed: bool,
    fluid_gen: u64,
    meals_tick: u64,
    captive_meals: Vec<plankton::CaptiveMeal>,
}

const MEAL_SLOTS: usize = 6;
const MOTE_COUNT: usize = 2600;
const MOTE_HALF_EXTENT: Vec2 = Vec2::new(26.0, 20.0);

#[godot_api]
impl INode for PrimordialSim {
    fn init(base: Base<Node>) -> Self {
        let mut fluid_bytes = PackedByteArray::new();
        fluid_bytes.resize(GRID_SIZE * GRID_SIZE * 8);
        Self {
            base,
            world: WorldSim::new(0x5012_0D1A_u64, GameMode::Ffa),
            motes: MoteField::new(MOTE_COUNT, MOTE_HALF_EXTENT),
            debris: DebrisField::default(),
            instances: Vec::with_capacity(MOTE_COUNT * MOTE_STRIDE),
            plume: Vec::new(),
            fluid_bytes,
            fluid_zeroed: true,
            fluid_gen: u64::MAX,
            meals_tick: u64::MAX,
            captive_meals: Vec::new(),
        }
    }
}

#[godot_api]
impl PrimordialSim {
    #[func]
    fn reset(&mut self, seed: i64, mode: i32) {
        self.world = WorldSim::new(seed as u64, GameMode::from_u8(mode.clamp(0, 3) as u8));
        self.fluid_gen = u64::MAX;
        self.meals_tick = u64::MAX;
    }

    #[func]
    fn reset_duel_round(&mut self) {
        self.world.reset_duel_round();
    }

    #[func]
    fn get_bout_state(&self) -> PackedInt32Array {
        let [score0, score1] = self.world.bout_scores.map(i32::from);
        let [offer0, offer1, offer2] = self.world.bout_offer.map(|kind| kind as u8 as i32);
        [score0, score1, self.world.bout_draft_peer, offer0, offer1, offer2, self.world.bout_winner].into()
    }

    #[func]
    fn apply_bout_graft(&mut self, peer_id: i32, offer_idx: i32, angle: f32) -> bool {
        self.world.apply_bout_graft(peer_id, offer_idx.max(0) as usize, angle)
    }

    #[func]
    fn reset_bout(&mut self) {
        self.world.reset_bout();
    }

    #[func]
    fn add_player(&mut self, peer_id: i32, is_ai: bool, team: i32) {
        self.world.add_player(peer_id, is_ai, team.clamp(0, 255) as u8);
    }

    #[func]
    fn remove_player(&mut self, peer_id: i32) {
        self.world.remove_player(peer_id);
    }

    #[func]
    fn ensure_solo_rivals(&mut self, count: i32) {
        self.world.ensure_solo_rivals(count.max(0) as usize);
    }

    #[func]
    fn set_player_input(&mut self, peer_id: i32, stroke: Vector2, aim: Vector2, buttons: i64, dive: i32) {
        let held = |bit: u32| buttons & 1 << bit != 0;
        self.world.set_player_input(
            peer_id,
            PlayerInput {
                move_x: stroke.x,
                move_z: stroke.y,
                aim_x: aim.x,
                aim_z: aim.y,
                depth_delta: dive.clamp(-1, 1) as i8,
                jet: held(0),
                shock: held(1),
                toxin_bomb: held(2),
                mitosis: held(3),
                tether_toggle: held(4),
                cocoon: held(5),
                chirp: held(6),
                parry: held(7),
                inhale: held(8),
                absorb: held(9),
                free_move: held(10),
            },
        );
    }

    #[func]
    fn stroke_toward(&self, peer_id: i32, cursor: Vector2, holding: bool) -> Vector2 {
        let cell = self.world.players.iter().find(|p| p.peer_id == peer_id);
        let stroke = cell.map_or(Vec2::ZERO, |p| p.stroke_toward(Vec2::new(cursor.x, cursor.y), holding));
        Vector2::new(stroke.x, stroke.y)
    }

    #[func]
    fn get_combat_feel(&self, peer_id: i32) -> Vector2 {
        let cell = self.world.players.iter().find(|p| p.peer_id == peer_id && p.alive);
        cell.map_or(Vector2::ZERO, |p| Vector2::new(p.charge.clamp(0.0, 1.0), (p.parry / 0.25).clamp(0.0, 1.0)))
    }

    #[func]
    fn get_combat_states(&self, peer_id: i32) -> PackedFloat32Array {
        let cell = self.world.players.iter().find(|p| p.peer_id == peer_id && p.alive);
        let states = cell.map_or([0.0; 5], |p| {
            let lunge = if p.lunge > 0.0 { 0.4 + 0.6 * p.strike_charge } else { 0.0 };
            [p.charge, p.parry / 0.25, p.recovery / 0.45, p.dash_timer / 0.23, lunge]
        });
        states.map(|ratio| ratio.clamp(0.0, 1.0)).into()
    }

    #[func]
    fn get_wounds_buffer(&mut self, peer_id: i32) -> PackedFloat32Array {
        let Some(p) = self.world.players.iter().find(|p| p.peer_id == peer_id) else {
            return PackedFloat32Array::new();
        };
        if p.wounds.is_empty() {
            return PackedFloat32Array::new();
        }
        self.instances.clear();
        for w in &p.wounds {
            self.instances.push(w.angle);
            self.instances.push(w.severity);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_grafts_buffer(&mut self, peer_id: i32) -> PackedFloat32Array {
        let Some(p) = self.world.players.iter().find(|p| p.peer_id == peer_id) else {
            return PackedFloat32Array::new();
        };
        if p.held_graft.is_none() && p.patches.is_empty() {
            return PackedFloat32Array::new();
        }
        self.instances.clear();
        let held = p.held_graft.map_or([0.0; 3], |held| [held.mount, held.donor_peer as f32, 1.0]);
        self.instances.extend(held);
        for patch in &p.patches {
            self.instances.extend([patch.angle, patch.size, patch.donor_peer as f32]);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn buy_organ(&mut self, peer_id: i32, organ_kind: i32, angle_offset: f32) -> bool {
        self.world.try_buy_organ(
            peer_id,
            OrganKind::from_u8(organ_kind.clamp(0, OrganKind::COUNT as i32 - 1) as u8),
            angle_offset,
        )
    }

    #[func]
    fn grant_organ(&mut self, peer_id: i32, organ_kind: i32, angle_offset: f32) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.attach_or_upgrade_organ(OrganKind::from_u8(organ_kind as u8), angle_offset);
        }
    }

    #[func]
    fn get_prices(&self, peer_id: i32) -> PackedFloat32Array {
        let bare = |p: &PlayerCell| OrganKind::ALL.iter().map(|&kind| p.price(kind, f32::NAN)).collect();
        self.world.players.iter().find(|p| p.peer_id == peer_id).map_or_else(PackedFloat32Array::new, bare)
    }

    #[func]
    fn price_at(&self, peer_id: i32, organ_kind: i32, angle: f32) -> f32 {
        let kind = OrganKind::from_u8(organ_kind as u8);
        self.world.players.iter().find(|p| p.peer_id == peer_id).map_or(0.0, |p| p.price(kind, angle))
    }

    #[func]
    fn get_links(&self, peer_id: i32) -> PackedVector2Array {
        let cell = self.world.players.iter().find(|p| p.peer_id == peer_id).unwrap();
        let ties = Synergy::ALL.into_iter().filter_map(|synergy| synergy.link(&cell.organs));
        ties.map(|(a, b)| Vector2::new(cell.organs[a].angle_offset, cell.organs[b].angle_offset)).collect()
    }

    #[func]
    fn get_genome(&mut self, peer_id: i32) -> PackedFloat32Array {
        let Some(p) = self.world.players.iter().find(|p| p.peer_id == peer_id) else {
            return PackedFloat32Array::new();
        };
        let absent = -1.0;
        self.instances.clear();
        self.instances.extend_from_slice(&[
            p.genome.synergies as f32,
            p.genome.offer.map_or(absent, |m| m as u8 as f32),
            p.genome.offer_timer,
            p.genome.sale.map_or(absent, |k| k as u8 as f32),
        ]);
        self.instances.extend(p.genome.mutations.iter().map(|m| *m as u8 as f32));
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn stage_organs(&mut self, peer_id: i32, flat: PackedFloat32Array) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.organs = flat
                .as_slice()
                .chunks_exact(5)
                .map(|o| {
                    let mut organ = OrganSlot::new(OrganKind::from_u8(o[0] as u8), o[1] as u8, o[2]);
                    organ.hp *= o[3];
                    organ.used = o[4];
                    organ
                })
                .collect();
            p.recompute_derived();
            p.regrow_body();
        }
    }

    #[func]
    fn stage_offer(&mut self, peer_id: i32, mutation: i32) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.genome.offer = Mutation::ALL.get(mutation as usize).copied();
            p.genome.offer_timer = 26.0;
        }
    }

    #[func]
    fn stage_boss(&mut self, kind: i32, at: Vector2) -> i32 {
        self.world.summon(BossKind::ALL[kind as usize], Vec2::new(at.x, at.y), DepthLayer::Pelagic)
    }

    #[func]
    fn stage_happening(&mut self, kind: i32) {
        self.world.unleash(HappeningKind::ALL[kind as usize]);
    }

    #[func]
    fn stage_build(&mut self, peer_id: i32, build: i32, organs: i32) {
        self.world.adopt_build(peer_id, build as usize, organs as usize);
    }

    #[func]
    fn stage_autopilot(&mut self, peer_id: i32, skill: f32) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.is_ai = true;
            p.skill = skill;
        }
    }

    #[func]
    fn stage_story(&self, peer_id: i32) -> PackedFloat32Array {
        let p = self.world.players.iter().find(|p| p.peer_id == peer_id).unwrap();
        let dealt = p.ledger.dealt.iter().sum::<f32>();
        PackedFloat32Array::from([p.kills as f32, p.ledger.deaths as f32, dealt, p.hp / p.max_hp].as_slice())
    }

    #[func]
    fn stage_obstacle(&mut self, kind: i32, at: Vector2, radius: f32) {
        let seed = 0.1 + self.world.obstacles.len() as f32 * 0.073;
        self.world.obstacles.push(Obstacle::new(ObstacleKind::ALL[kind as usize], Vec2::new(at.x, at.y), 0.0, radius, seed));
    }

    #[func]
    fn stage_wave(&mut self, kind: i32, at: Vector2) {
        self.world.waves.push(Wave { kind: WaveKind::ALL[kind as usize], pos: Vec2::new(at.x, at.y), y: 0.0, reach: 5.0, age: 0.0 });
    }

    #[func]
    fn stage_calm(&mut self) {
        self.world.obstacles.clear();
        self.world.boss_timer = f32::MAX;
        self.world.happening_timer = f32::MAX;
    }

    #[func]
    fn get_build_names(&self) -> PackedStringArray {
        BUILDS.iter().map(|b| GString::from(b.name)).collect()
    }

    #[func]
    fn get_obstacles_buffer(&mut self, mats: bool, ahead: f32) -> PackedFloat32Array {
        if self.world.obstacles.is_empty() {
            return PackedFloat32Array::new();
        }
        write_obstacles(&self.world, mats, ahead, &mut self.instances);
        if self.instances.is_empty() {
            return PackedFloat32Array::new();
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_waves_buffer(&mut self) -> PackedFloat32Array {
        if self.world.waves.is_empty() {
            return PackedFloat32Array::new();
        }
        write_waves(&self.world, &mut self.instances);
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_holes_buffer(&mut self) -> PackedFloat32Array {
        if !self.world.players.iter().any(|p| p.alive && p.inhale > 0.0) {
            return PackedFloat32Array::new();
        }
        write_holes(&self.world, &mut self.instances);
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn stage_wound(&mut self, peer_id: i32, mount: f32, severity: f32) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            p.body.wound(mount, severity);
        }
    }

    #[func]
    fn stage_player(&mut self, peer_id: i32, at: Vector2, heading: f32, mass: f32, health: f32) {
        for p in self.world.players.iter_mut().filter(|p| p.peer_id == peer_id) {
            (p.pos, p.heading, p.mass) = (Vec2::new(at.x, at.y), heading, mass);
            (p.depth, p.y) = (DepthLayer::Pelagic, DepthLayer::Pelagic.y_height());
            p.recompute_derived();
            p.regrow_body();
            p.hp = p.max_hp * health;
        }
    }

    #[func]
    fn move_organ(&mut self, peer_id: i32, slot_idx: i32, new_angle: f32) -> bool {
        if slot_idx < 0 {
            return false;
        }
        self.world.try_move_organ(peer_id, slot_idx as usize, new_angle)
    }

    #[func]
    fn remove_organ(&mut self, peer_id: i32, slot_idx: i32) -> bool {
        if slot_idx < 0 {
            return false;
        }
        self.world.try_remove_organ(peer_id, slot_idx as usize)
    }

    #[func]
    fn shape_body(&mut self, peer_id: i32, stretch: f32) {
        self.world.shape_body(peer_id, stretch);
    }

    #[func]
    fn get_upwellings(&self) -> PackedVector2Array {
        upwellings().iter().map(|p| Vector2::new(p.x, p.y)).collect()
    }

    #[func]
    fn step_sim(&mut self, dt: f32) {
        self.world.step(dt);
    }

    #[func]
    fn settle(&mut self, peer_id: i32, dt: f32) {
        self.world.settle(peer_id, dt);
    }

    #[func]
    fn predict(&mut self, dt: f32) {
        self.world.predict(dt);
    }

    #[func]
    fn step_drift(&mut self, focus: Vector2, dt: f32) {
        self.motes.step(&self.world.fluid, Vec2::new(focus.x, focus.y), dt);
        if !self.debris.is_empty() {
            self.debris.step(&self.world.fluid, dt);
            self.debris.collide(self.world.players.iter().filter(|p| p.alive).map(|p| (p.y, &p.body)));
        }
    }

    #[func]
    fn burst(&mut self, kind: i32, count: i32, at: Vector3, vel: Vector2, spread: f32, radius: f32, color: Color) {
        self.debris.burst(Burst {
            kind: DebrisKind::from_u8(kind as u8),
            count: count as usize,
            at: Vec2::new(at.x, at.z),
            y: at.y,
            vel: Vec2::new(vel.x, vel.y),
            spread,
            radius,
            color: [color.r, color.g, color.b],
        });
    }

    #[func]
    fn get_motes_buffer(&mut self) -> PackedFloat32Array {
        self.motes.write_instances(&mut self.instances);
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_debris_buffer(&mut self, ichor: bool) -> PackedFloat32Array {
        if self.debris.is_empty() {
            return PackedFloat32Array::new();
        }
        self.debris.write_instances(ichor, &mut self.instances);
        if self.instances.is_empty() {
            return PackedFloat32Array::new();
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn has_plume(&self) -> bool {
        !self.world.bombs.is_empty()
    }

    #[func]
    fn get_plankton_buffer(&mut self, ahead: f32) -> PackedFloat32Array {
        if !self.world.wilds_enabled
            && self.world.pickups.is_empty()
            && self.world.darts.is_empty()
            && self.world.primitives.iter().all(|m| !m.active)
        {
            return PackedFloat32Array::new();
        }
        write_plankton(&self.world, ahead, &mut self.instances);
        write_darts(&self.world, ahead, &mut self.instances);
        if self.instances.is_empty() {
            return PackedFloat32Array::new();
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_genes_flat(&mut self, ahead: f32) -> PackedFloat32Array {
        if self.world.pickups.is_empty() {
            return PackedFloat32Array::new();
        }
        write_genes(&self.world, ahead, &mut self.instances);
        if self.instances.is_empty() {
            return PackedFloat32Array::new();
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_plume(&mut self, focus: Vector2, y: f32) -> PackedByteArray {
        rasterize_plume(&self.world.bombs, Vec2::new(focus.x, focus.y), y, &mut self.plume);
        PackedByteArray::from(self.plume.as_slice())
    }

    #[func]
    fn get_creature_flat(&mut self, peer_id: i32) -> PackedFloat32Array {
        let Some(p) = self.world.players.iter().find(|p| p.peer_id == peer_id) else {
            return PackedFloat32Array::new();
        };
        let body = &p.body;
        let origin = body.origin();
        let (neg_s, neg_c) = (-body.angle).sin_cos();
        let inv_scale = 1.0 / body.scale;
        let to_rest = |pt: Vec2| {
            let d = pt - origin;
            Vec2::new((d.x * neg_c - d.y * neg_s) * inv_scale, (d.x * neg_s + d.y * neg_c) * inv_scale)
        };
        let core = to_rest(body.core.pos);
        self.instances.clear();
        self.instances.extend_from_slice(&[
            origin.x,
            p.y,
            origin.y,
            body.angle,
            body.scale,
            body.vel.x,
            body.vel.y,
            body.spin,
            p.rise,
            p.stun,
            if p.jetting() { 1.0 } else { 0.0 },
            p.shock_cooldown,
            p.bomb_cooldown,
            p.hit_flash,
            body.rest_area() / body.area().max(0.1),
            core.x,
            core.y,
            p.input.move_x,
            -p.input.move_z,
            body.tails.len() as f32,
            body.stretch,
            p.tongues.len() as f32,
            if p.in_upwelling() { 1.0 } else { 0.0 },
            if p.can_dive(-1) { 1.0 } else { 0.0 },
            if p.can_dive(1) { 1.0 } else { 0.0 },
            if p.tongues.is_empty() { (1.0 - p.tongue_cooldown / tongue::RELOAD_SECONDS).clamp(0.0, 1.0) } else { 0.0 },
            p.parry,
            p.inhale,
            p.riposte,
            p.ambush,
            p.boss.map_or(-1.0, |b| b as u8 as f32),
            if p.hidden { 1.0 } else { 0.0 },
            if p.wired(Synergy::LiveShell) { 1.0 } else { 0.0 },
            p.limbs.len() as f32,
            p.dash_cooldown,
            p.parry_cooldown,
            p.vacuole_cooldown,
            p.dart_cooldown,
            p.venom,
            p.genome.mutations.iter().any(|m| *m == Mutation::Gigantism) as u8 as f32,
        ]);
        let outlines = body::rest_outlines();
        for (i, node) in body.nodes.iter().enumerate() {
            let shift = to_rest(node.pos) - outlines[i];
            self.instances.extend_from_slice(&[shift.x, shift.y]);
        }
        self.instances.extend_from_slice(&body.wounds);
        self.instances.extend_from_slice(&body.cracks);
        if self.meals_tick != self.world.tick {
            self.meals_tick = self.world.tick;
            plankton::collect_meals(&self.world, &mut self.captive_meals);
        }
        plankton::write_cached_meals(&self.captive_meals, peer_id, origin, neg_s, neg_c, inv_scale, MEAL_SLOTS, &mut self.instances);
        for tail in &body.tails {
            self.instances.push(tail.level as f32);
            for point in &tail.points {
                let q = to_rest(point.pos);
                self.instances.extend_from_slice(&[q.x, q.y]);
            }
        }
        for tongue in &p.tongues {
            self.instances.push(tongue.level as f32);
            for point in tongue.curve(p, self.world.time) {
                let q = to_rest(point);
                self.instances.extend_from_slice(&[q.x, q.y]);
            }
        }
        for limb in &p.limbs {
            self.instances.push(1.0);
            for point in limb.curve(body) {
                let q = to_rest(point);
                self.instances.extend_from_slice(&[q.x, q.y]);
            }
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_match_meta(&self) -> PackedFloat32Array {
        let data = [
            self.world.time,
            self.world.phase as u8 as f32,
            self.world.arena_radius,
            self.world.winner_peer as f32,
            SHORE_RADIUS,
        ];
        PackedFloat32Array::from(&data[..])
    }

    #[func]
    fn get_pond_drama(&self) -> PackedFloat32Array {
        let king_peer = self.world.king_peer();
        let king = self.world.players.iter().find(|p| p.peer_id == king_peer);
        let [peer, king_x, king_z, kills] = king.map_or([0.0; 4], |p| [king_peer as f32, p.pos.x, p.pos.y, p.kills as f32]);
        let [feasting, feast_x, feast_z, feast_left] = self.world.feast_pos().map_or([0.0; 4], |(at, left)| [1.0, at.x, at.y, left]);
        PackedFloat32Array::from([peer, king_x, king_z, kills, feasting, feast_x, feast_z, feast_left].as_slice())
    }

    #[func]
    fn get_primitives_flat(&mut self) -> PackedFloat32Array {
        self.instances.clear();
        for pr in &self.world.primitives {
            if !pr.active {
                continue;
            }
            self.instances.extend_from_slice(&[
                pr.pos.x,
                pr.y,
                pr.pos.y,
                pr.heading,
                pr.radius,
                pr.species as u8 as f32,
                pr.phase,
                pr.owner_peer as f32,
                pr.digest,
                pr.vel.len(),
            ]);
        }
        if self.instances.is_empty() {
            return PackedFloat32Array::new();
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_players_flat(&mut self) -> PackedFloat32Array {
        self.instances.clear();
        for p in &self.world.players {
            self.instances.extend_from_slice(&[
                p.peer_id as f32,
                if p.is_ai { 1.0 } else { 0.0 },
                p.team as f32,
                if p.alive { 1.0 } else { 0.0 },
                p.pos.x,
                p.y,
                p.pos.y,
                p.vel.x,
                p.vel.y,
                p.heading,
                p.depth as u8 as f32,
                p.radius(),
                p.hp,
                p.max_hp,
                p.energy,
                p.max_energy,
                p.dna,
                p.shore_progress,
                if p.cocoon_active { 1.0 } else { 0.0 },
                p.hit_flash,
            ]);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_player_organs_flat(&mut self, peer_id: i32) -> PackedFloat32Array {
        let Some(p) = self.world.players.iter().find(|p| p.peer_id == peer_id) else {
            return PackedFloat32Array::new();
        };
        if p.organs.is_empty() {
            return PackedFloat32Array::new();
        }
        let body = &p.body;
        let origin = body.origin();
        let (neg_s, neg_c) = (-body.angle).sin_cos();
        let inv_scale = 1.0 / body.scale;
        self.instances.clear();
        for (slot, o) in p.organs.iter().enumerate() {
            let socket = p.socket(slot);
            let d = socket.at - origin;
            let ax = (d.x * neg_c - d.y * neg_s) * inv_scale;
            let ay = (d.x * neg_s + d.y * neg_c) * inv_scale;
            let tilt = socket.out.angle() - body.angle;
            let carried = p.on_limb(slot) as u8 as f32;
            self.instances.extend_from_slice(&[o.kind as u8 as f32, o.level as f32, o.angle_offset, o.hp_ratio(), o.used, o.potency(), carried, ax, ay, tilt]);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_arcs_flat(&mut self) -> PackedFloat32Array {
        if self.world.arcs.is_empty() {
            return PackedFloat32Array::new();
        }
        self.instances.clear();
        for a in &self.world.arcs {
            self.instances.extend_from_slice(&a.from);
            self.instances.extend_from_slice(&a.to);
            self.instances.push(a.intensity);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn drain_events_flat(&mut self) -> PackedFloat32Array {
        if self.world.events.is_empty() {
            return PackedFloat32Array::new();
        }
        let events = self.world.drain_events();
        self.instances.clear();
        for e in events {
            self.instances.extend_from_slice(&[e.kind as f32, e.x, e.y, e.z, e.param_a, e.param_b]);
        }
        PackedFloat32Array::from(self.instances.as_slice())
    }

    #[func]
    fn get_fluid_velocities(&mut self) -> PackedByteArray {
        if self.world.fluid.calm_water {
            if !self.fluid_zeroed {
                self.fluid_bytes.as_mut_slice().fill(0);
                self.fluid_zeroed = true;
                self.fluid_gen = u64::MAX;
            }
            return self.fluid_bytes.clone();
        }
        let epoch = self.world.fluid.generation();
        if !self.fluid_zeroed && self.fluid_gen == epoch {
            return self.fluid_bytes.clone();
        }
        self.fluid_zeroed = false;
        self.fluid_gen = epoch;
        self.world.fluid.write_velocities(self.fluid_bytes.as_mut_slice());
        self.fluid_bytes.clone()
    }

    #[func]
    fn encode_snapshot(&self) -> PackedByteArray {
        let bytes = self.world.encode_network_snapshot();
        PackedByteArray::from(bytes.as_slice())
    }

    #[func]
    fn apply_snapshot(&mut self, bytes: PackedByteArray) -> bool {
        self.world.apply_network_snapshot(bytes.as_slice())
    }
}
