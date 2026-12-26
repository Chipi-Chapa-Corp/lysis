use crate::body::{rotate, segment_hits_disc};
use crate::builds::BUILDS;
use crate::motion::LUNGE_ENERGY;
use crate::combat::{coil_range, storm_reach, Dart, DART_ENERGY, DART_RANGE, DART_SPEED, LAYER_REACH, STORM_GATHER, STORM_MIN_PUFFS, STORM_SPARK};
use crate::genome::Synergy;
use crate::hit::FAN_ARC;
use crate::instinct::Instinct;
use crate::limb::{Limb, SWIVEL};
use crate::terrain::Obstacle;
use crate::types::*;
use crate::wilds::BossKind;
use crate::world::{nearest_upwelling, wrap_angle, Pickup, PlayerCell, Primitive, SporeBomb, MAX_ORGANS};

const ENGAGE_RADIUS: f32 = 14.0;
const HUNT_RADIUS: f32 = 17.0;
const CROSS_LAYER_RADIUS: f32 = 10.0;
const CROSS_LAYER_HUNT: f32 = 14.0;
const TETHER: f32 = 20.0;
const AT_GRIPS: f32 = 7.0;
const FLIGHT_SPEED: f32 = 2.5;
const CHASE_SECONDS: f32 = 5.0;
const TAILING_TOLL: f32 = 0.7;
const SCREENED_TOLL: f32 = 3.0;
const TRUCE_SECONDS: f32 = 9.0;
const FRESH_GRUDGE: f32 = 6.5;
const BOLD: f32 = 0.6;
const STORM_ENERGY: f32 = 70.0;
const POINT_BLANK: f32 = 0.8;
const GULP_REACH: f32 = 5.5;
const POUNCE_REACH: f32 = 8.0;
pub(crate) const HUMAN_LATENCY: usize = 13;

const HAND_LEAD: f32 = 0.18;
const WEAVE_GAP: f32 = 4.0;
const COVER_REACH: f32 = 14.0;
const RAM_ALARM: f32 = 7.0;
const CLUMSINESS: f32 = 0.4;
const SWIM_SPEED: f32 = 7.3;
const FURTHEST_LEAD: f32 = 0.5;
const STARING: f32 = 0.8;
const SLIP_GAP: f32 = 0.8;
const PIVOT_GAP: f32 = 3.0;
const PIVOT_SIDE: f32 = 0.8;
const PIVOT_BRAKE: f32 = 0.5;

const BOUT_SECONDS: (f32, f32) = (1.85, 2.75);
const GOLDEN: f32 = 0.618_034;
const BOUT_STAGGER: f32 = 0.35;
const OPENING_BEAT: f32 = 0.55;
const JAB_CHARGE: f32 = 0.1;
const LUNGE_CHARGE: (f32, f32) = (0.55, 0.90);
const COMMIT_CHARGE: f32 = 0.22;
const STRIKE_REACH: (f32, f32) = (6.0, 10.0);
const CLINCH: f32 = 3.5;
const DUEL_RING: f32 = 6.8;
const PRESSING_RING: f32 = 4.5;
const RESET_RING: (f32, f32) = (8.0, 9.5);
const RING_SLACK: f32 = 1.5;
const WINDED: f32 = 24.0;
const STRAFE_SECONDS: f32 = 1.2;
const PUNISH_CHARGE: f32 = 0.3;
const LEADING_CHARGE: f32 = 0.15;
const DASH_BREATHER: f32 = 0.35;
const BRACED_CHARGE: f32 = 0.55;
const BRACE_GAP: f32 = 8.5;
const LUNGE_ALARM: f32 = 9.5;
const LUNGE_RUSH: f32 = 10.0;
const PARRY_ODDS: f32 = 0.14;
const SLIP_ODDS: f32 = 0.18;
const VAULT_ODDS: f32 = 0.22;
const VAULT_GAP: f32 = 5.5;
const VAULT_LEAN: f32 = 0.5;
const DUEL_LEAD: f32 = 0.0;
const DASH_ROOM: f32 = 4.5;
const WALL_BERTH: f32 = 2.5;
const PINNED_ROOM: f32 = 1.2;
const KNOCK_ROOM: f32 = 6.0;
const KNOCK_ARC: f32 = 0.4;

const GUN_GAP: (f32, f32) = (4.5, DART_RANGE);
const GUN_CONE: f32 = 0.85;
const SURF_LEAN: f32 = 0.7;
const SPRAY_GAP: f32 = 6.5;
const SPRAY_CONE: f32 = 0.9;
const SPRAY_RESERVE: f32 = 60.0;
const BOLT_RESERVE: f32 = 52.0;
const STORM_NERVE: f32 = 0.45;
const BUCKLER_GAP: f32 = 0.9;

#[derive(Clone, Debug)]
pub struct BodyProfile {
    pub front: Option<f32>,
    pub plate: Option<f32>,
    pub has_limb: bool,
    pub has_gun: bool,
    pub jet_push_local: Vec2,
}

impl PlayerCell {
    pub fn build_name(&self) -> &'static str {
        BUILDS[self.build].name
    }
}

impl BodyProfile {
    pub fn from_cell(cell: &PlayerCell) -> Self {
        let strongest = |rate: &dyn Fn(&OrganSlot) -> Option<f32>| {
            let best = cell.organs.iter().filter_map(|o| rate(o).map(|r| (r - o.angle_offset.abs() * 0.01, o.angle_offset)));
            best.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at)| at)
        };
        let level = |o: &OrganSlot| Some(o.level as f32);
        let leading = |wanted: &dyn Fn(OrganKind) -> bool| strongest(&|o| level(o).filter(|_| wanted(o.kind))).map(|at| at * 0.6);
        let gun = leading(&|kind| kind == OrganKind::Needler);
        let arm = leading(&|kind| kind == OrganKind::Limb);
        let wielding = arm.filter(|_| cell.limbs.iter().any(|l| cell.tool_on(l).is_some()));
        let blade = leading(&OrganKind::is_blade);
        let plate = strongest(&|o| (o.kind == OrganKind::Armor).then_some(o.hp));
        let ram = plate.filter(|_| cell.wired(Synergy::Battering));
        let maw = strongest(&|o| level(o).filter(|_| o.kind == OrganKind::Vacuole && cell.wired(Synergy::Undertow)));
        let jets = cell.organs.iter().filter(|o| o.kind == OrganKind::Jet);
        let jet_push = jets.fold(Vec2::ZERO, |sum, o| sum - Vec2::from_angle(o.angle_offset) * o.level as f32);
        Self { front: maw.or(ram).or(wielding).or(blade).or(gun).or(arm), plate, has_limb: arm.is_some(), has_gun: gun.is_some(), jet_push_local: jet_push.normalized() }
    }
}

#[derive(Clone, Debug)]
pub struct EnemySnapshot {
    pub peer_id: i32,
    pub team: u8,
    pub pos: Vec2,
    pub vel: Vec2,
    pub y: f32,
    pub depth: DepthLayer,
    pub heading: f32,
    pub hp_ratio: f32,
    pub armor_angles: Vec<f32>,
    pub weapon_angles: Vec<f32>,
    pub newborn: bool,
    pub hidden: bool,
    pub fans: Vec<f32>,
    pub helplessness: f32,
    pub gun: bool,
    pub gust: f32,
    pub ramming: bool,
    pub coiled: bool,
    pub charge: f32,
    pub lunge: f32,
    pub radius: f32,
    pub reach: f32,
}

impl EnemySnapshot {
    pub fn from_cell(cell: &PlayerCell) -> Self {
        let mounts = |wanted: &dyn Fn(OrganKind) -> bool| cell.organs.iter().filter(|o| wanted(o.kind)).map(|o| o.angle_offset).collect();
        Self {
            peer_id: cell.peer_id,
            team: cell.team,
            pos: cell.pos,
            vel: cell.vel,
            y: cell.y,
            depth: cell.depth,
            heading: cell.heading,
            hp_ratio: cell.hp_ratio(),
            armor_angles: mounts(&|kind| kind == OrganKind::Armor),
            weapon_angles: mounts(&|kind| matches!(kind, OrganKind::Spike | OrganKind::Mandible)),
            newborn: cell.infancy > 0.0,
            hidden: cell.hidden,
            fans: if cell.parry > 0.0 { cell.fans().collect() } else { Vec::new() },
            helplessness: cell.helplessness(),
            gun: cell.energy >= DART_ENERGY && cell.organs.iter().any(|o| o.kind == OrganKind::Needler),
            gust: cell.suction(),
            ramming: cell.ramming > 0.0 && cell.wired(Synergy::Battering),
            coiled: cell.dash_cooldown <= 0.0 && cell.energy >= LUNGE_ENERGY && cell.organs.iter().any(|o| o.kind.is_blade()),
            charge: cell.charge,
            lunge: cell.lunge,
            radius: cell.radius(),
            reach: cell.limbs.iter().map(|l| cell.hand_reach(l)).fold(0.9, f32::max),
        }
    }

    pub fn best_weak_world_dir(&self, attacker_pos: Vec2) -> Vec2 {
        let mut best_dir = (attacker_pos - self.pos).normalized();
        let mut best_cost = f32::MAX;
        let current_rel = (attacker_pos - self.pos).angle();

        for i in 0..8 {
            let local_ang = (i as f32) * (core::f32::consts::TAU / 8.0) - core::f32::consts::PI;
            let world_ang = wrap_angle(self.heading + local_ang);
            let mut cost = wrap_angle(world_ang - current_rel).abs() * 0.45;
            for &arm in &self.armor_angles {
                let d = wrap_angle(local_ang - arm).abs();
                let safe_arc = OrganKind::Armor.block_arc() + 0.16;
                if d < safe_arc {
                    cost += 4.5 + (safe_arc - d) * 6.0;
                }
            }
            for &weap in &self.weapon_angles {
                let d = wrap_angle(local_ang - weap).abs();
                let safe_arc = OrganKind::Spike.block_arc() + 0.12;
                if d < safe_arc {
                    cost += 2.0 + (safe_arc - d) * 3.5;
                }
            }
            if cost < best_cost {
                best_cost = cost;
                best_dir = Vec2::from_angle(world_ang);
            }
        }
        best_dir
    }
}

#[derive(Clone)]
pub(crate) struct Sight {
    pub enemies: Vec<EnemySnapshot>,
    pub darts: Vec<Dart>,
}

impl Sight {
    pub fn of(players: &[PlayerCell], darts: &[Dart]) -> Self {
        Self { enemies: players.iter().filter(|p| p.alive).map(EnemySnapshot::from_cell).collect(), darts: darts.to_vec() }
    }

    pub fn projected(&self, seconds: f32) -> Self {
        let mut sight = self.clone();
        sight.enemies.iter_mut().for_each(|e| e.pos += e.vel * seconds);
        sight.darts.iter_mut().for_each(|d| d.pos += d.vel * seconds);
        sight
    }
}

pub struct AiContext<'a> {
    pub time: f32,
    pub mode: GameMode,
    pub phase: MatchPhase,
    pub arena_radius: f32,
    pub enemies: &'a [EnemySnapshot],
    pub pickups: &'a [Pickup],
    pub primitives: &'a [Primitive],
    pub bombs: &'a [SporeBomb],
    pub darts: &'a [Dart],
    pub obstacles: &'a [Obstacle],
}

pub fn reaction_ticks(skill: f32) -> i32 {
    (24.0 - 18.0 * skill) as i32
}

fn chance(seed: f32) -> f32 {
    (seed.sin() * 43758.547).fract().abs()
}

fn between((low, high): (f32, f32), share: f32) -> f32 {
    low + (high - low) * share
}

#[derive(Default)]
struct Plan {
    way: Vec2,
    facing: Option<f32>,
    aim: Vec2,
    dive: i8,
    jet: bool,
    shock: bool,
    spray: bool,
    parry: bool,
    inhale: bool,
    lash: bool,
    pivot: bool,
}

pub fn decide_input(cell: &PlayerCell, ctx: &AiContext<'_>) -> (PlayerInput, Option<f32>) {
    if ctx.mode == GameMode::Duel {
        return (duel(cell, ctx), None);
    }
    let profile = BodyProfile::from_cell(cell);
    let enemy = select_primary_enemy(cell, ctx);
    let mut plan = match enemy {
        Some(enemy) => fight(cell, &profile, enemy, ctx),
        None => Plan { way: select_forage_direction(cell, ctx), aim: cell.pos + Vec2::from_angle(cell.heading), ..Plan::default() },
    };

    if ctx.phase == MatchPhase::DryingPuddle && cell.depth != DepthLayer::Surface {
        plan.dive = -1;
    }
    let to_upwelling = nearest_upwelling(cell.pos) - cell.pos;
    let into_danger = enemy.is_some_and(|e| (e.y - cell.y).abs() < LAYER_REACH && (e.pos - cell.pos).dot(to_upwelling) > 0.0);
    if plan.dive != 0 && !cell.in_upwelling() && !into_danger {
        plan.way = to_upwelling.normalized();
        plan.facing = None;
    }

    let bomb_dodge = compute_bomb_dodge(cell, ctx.bombs);
    let wall_push = compute_wall_avoidance(cell.pos, ctx.arena_radius);
    let way = (plan.way + bomb_dodge * 1.8 + wall_push * 1.6 + skirt(cell, ctx.obstacles) * 1.5).normalized();
    let heading = plan.facing.filter(|_| bomb_dodge.len_sq() <= 0.25).unwrap_or_else(|| way.angle());
    let kicking = profile.jet_push_local == Vec2::ZERO && Vec2::from_angle(cell.heading).dot(way) > 0.8;
    let pushed = kicking || rotate(profile.jet_push_local, cell.heading).dot(way) > 0.45;

    let whirling = cell.boss == Some(BossKind::Dynamo) && enemy.is_some_and(|e| (e.pos - cell.pos).len() < 9.0);
    let input = PlayerInput {
        move_x: if whirling { 1.0 } else { steer(cell.heading, cell.ang_vel, heading) },
        move_z: if plan.pivot { PIVOT_BRAKE } else { throttle_toward(cell.heading, way) },
        aim_x: plan.aim.x,
        aim_z: plan.aim.y,
        jet: plan.jet && (pushed || cell.lunge < 0.0),
        shock: plan.shock,
        toxin_bomb: plan.spray,
        depth_delta: plan.dive,
        mitosis: cell.dna > 98.0 && cell.mitosis_cooldown <= 0.0 && enemy.is_some(),
        tether_toggle: plan.lash,
        cocoon: false,
        chirp: false,
        parry: plan.parry,
        inhale: plan.inhale,
        absorb: cell.genome.offer.is_some_and(|m| {
            let useful = m.organ().is_none_or(|kind| cell.organs.iter().any(|o| o.kind == kind));
            useful || chance(cell.whim as f32 + m as u8 as f32) < 0.4
        }),
        free_move: false,
    };
    (input, (!whirling).then_some(heading))
}

#[derive(Clone, Copy, PartialEq)]
enum Gambit {
    Lunge,
    Jab,
    Feint,
    Stalk,
}

struct Bout {
    seed: f32,
    phase: f32,
    charge: f32,
    gambit: Gambit,
}

impl Bout {
    fn seconds(peer_id: i32) -> f32 {
        between(BOUT_SECONDS, (peer_id as f32 * GOLDEN).rem_euclid(1.0))
    }

    fn read(cell: &PlayerCell, time: f32) -> Self {
        let (seconds, whim) = (Self::seconds(cell.peer_id), cell.whim as f32);
        let clock = time / seconds + chance(whim);
        let seed = clock.floor() * 7.3 + whim * 1.9;
        let gambit = match chance(seed) {
            roll if roll < 0.52 => Gambit::Lunge,
            roll if roll < 0.68 => Gambit::Jab,
            roll if roll < 0.82 => Gambit::Feint,
            _ => Gambit::Stalk,
        };
        let charge = match gambit {
            Gambit::Jab => JAB_CHARGE,
            _ => between(LUNGE_CHARGE, chance(seed + 1.0)),
        };
        Self { seed, phase: clock.fract() * seconds - chance(seed + 2.0) * BOUT_STAGGER, charge, gambit }
    }
}

struct Wall {
    out: Vec2,
    room: f32,
}

fn walls<'a>(at: Vec2, y: f32, ctx: &'a AiContext<'_>) -> impl Iterator<Item = Wall> + 'a {
    let rocks = ctx.obstacles.iter().filter(move |o| o.solid() && (o.y - y).abs() < LAYER_REACH);
    let rim = Wall { out: -at.normalized(), room: ctx.arena_radius - at.len() };
    rocks.map(move |o| Wall { out: (at - o.pos).normalized(), room: (at - o.pos).len() - o.radius }).chain([rim])
}

fn nearest_wall(at: Vec2, y: f32, ctx: &AiContext<'_>) -> Wall {
    walls(at, y, ctx).min_by(|a, b| a.room.total_cmp(&b.room)).unwrap()
}

fn incoming_dart<'a>(cell: &PlayerCell, darts: &'a [Dart]) -> Option<&'a Dart> {
    darts.iter().find(|d| {
        let gap = cell.pos - d.pos;
        d.owner_peer != cell.peer_id && (d.y - cell.y).abs() < LAYER_REACH && gap.len() < 6.0 && d.vel.normalized().dot(gap.normalized()) > 0.9
    })
}

fn storm_fuel(cell: &PlayerCell, bombs: &[SporeBomb]) -> Option<f32> {
    let puffs = |reach: &dyn Fn(f32) -> f32| bombs.iter().filter(|b| (b.y - cell.y).abs() < LAYER_REACH && (b.pos - cell.pos).len() < reach(b.radius)).count();
    (puffs(&|size| cell.radius() + size + STORM_SPARK) >= STORM_MIN_PUFFS).then(|| puffs(&|_| STORM_GATHER) as f32)
}

fn duel(cell: &PlayerCell, ctx: &AiContext<'_>) -> PlayerInput {
    let Some(enemy) = ctx.enemies.iter().find(|e| e.peer_id != cell.peer_id) else {
        return PlayerInput { free_move: true, ..PlayerInput::default() };
    };
    let to_enemy = enemy.pos - cell.pos;
    let (gap, toward) = (to_enemy.len(), to_enemy.normalized());
    let side = toward.perp();
    let bout = Bout::read(cell, ctx.time);
    let room = |at: Vec2| nearest_wall(at, cell.y, ctx).room - cell.radius();
    let screen = ctx.obstacles.iter().find(|o| o.solid() && (o.y - cell.y).abs() < LAYER_REACH && segment_hits_disc(cell.pos, enemy.pos, o.pos, o.radius));

    let backstop = nearest_wall(enemy.pos, enemy.y, ctx);
    let off_line = wrap_angle(backstop.out.angle() - (-toward).angle());
    let knockable = backstop.room < KNOCK_ROOM;
    let lined_up = knockable && off_line.abs() < KNOCK_ARC;

    let opening = enemy.helplessness > 0.0;
    let barred = enemy.fans.iter().any(|fan| wrap_angle(fan - (-toward).angle()).abs() < FAN_ARC);
    let stared_at = Vec2::from_angle(enemy.heading).dot(-toward) > STARING;
    let lunged_at = enemy.lunge > 0.0 && gap < LUNGE_ALARM && enemy.vel.dot(-toward) > LUNGE_RUSH;
    let braced_at = enemy.charge > BRACED_CHARGE && gap < BRACE_GAP;
    let threatened = stared_at && (lunged_at || braced_at);
    let reflex = chance(bout.seed + 3.0);
    let can_dash = cell.dash_cooldown <= 0.0 && cell.energy > WINDED;
    let winded = cell.energy < WINDED;

    let mounts = |kind: OrganKind| (0..cell.organs.len()).filter(move |&slot| cell.organs[slot].kind == kind).map(|slot| cell.socket(slot).out);
    let trained = mounts(OrganKind::Needler).any(|out| wrap_angle(out.angle() - toward.angle()).abs() < GUN_CONE);
    let gland = mounts(OrganKind::Toxin).next();
    let coils = cell.free_coils();
    let bladeless = !cell.organs.iter().any(|o| o.kind.is_blade());
    let skirmishing = bladeless && (trained || gland.is_some() || coils > 0.0);

    let parry = threatened && reflex < PARRY_ODDS && cell.charge == 0.0 && cell.parry_cooldown <= 0.0;
    let slipping = threatened && (PARRY_ODDS..PARRY_ODDS + SLIP_ODDS).contains(&reflex);
    let yielding = enemy.charge > LEADING_CHARGE && reflex < PARRY_ODDS + SLIP_ODDS;
    let exchanged = cell.lunge_cooldown > 0.0 || cell.dash_cooldown > DASH_BREATHER || cell.aggro_timer > FRESH_GRUDGE;
    let resetting = cell.lunge == 0.0 && cell.charge == 0.0 && exchanged && (!opening || cell.lunge_cooldown > 0.0);

    let enough = if gap < CLINCH {
        JAB_CHARGE
    } else if opening {
        PUNISH_CHARGE
    } else {
        bout.charge
    };
    let clear = screen.is_none();
    let in_range = gap < between(STRIKE_REACH, enough) && clear;
    let pinned = room(cell.pos) < PINNED_ROOM && gap < DUEL_RING && stared_at && !opening;
    let feinting = bout.gambit == Gambit::Feint && cell.charge >= bout.charge && !opening;
    let vaulting = resetting && gap < VAULT_GAP && chance(bout.seed + 4.0) < VAULT_ODDS;
    let pouncing = opening && !resetting && clear && cell.charge == 0.0 && (between(STRIKE_REACH, enough)..STRIKE_REACH.1 + DASH_ROOM).contains(&gap);
    let dash = can_dash && !parry && (slipping || pinned || feinting || vaulting || pouncing);
    let committed = cell.charge > COMMIT_CHARGE && !dash;

    let eager = opening || (0.0..OPENING_BEAT).contains(&bout.phase) && (lined_up || !skirmishing && bout.gambit != Gambit::Stalk);
    let winding = if cell.charge > 0.0 { cell.charge < enough || barred } else { eager && in_range && !winded && !parry && !resetting && (opening || !yielding) };
    let shock = winding || dash && cell.charge > 0.0;
    let striking = cell.lunge > 0.0 || cell.charge > 0.0 && !shock;
    let idle = !parry && !dash && !shock && !striking;

    let surfing = idle && trained && stared_at && lunged_at && !winded && cell.dart_cooldown <= 0.0;
    let shooting = idle && trained && clear && !barred && cell.energy > WINDED + DART_ENERGY && (GUN_GAP.0..GUN_GAP.1).contains(&gap);
    let spraying = gland.is_some() && clear && gap < SPRAY_GAP && cell.energy > if resetting || !enemy.armor_angles.is_empty() { WINDED } else { SPRAY_RESERVE };
    let span = gap - enemy.radius;
    let zap = coils > 0.0 && clear && !barred && match storm_fuel(cell, ctx.bombs) {
        Some(fuel) => span < storm_reach(fuel) && cell.hp_ratio() > STORM_NERVE,
        None => span - cell.radius() < coil_range(coils) && cell.energy > BOLT_RESERVE,
    };
    let dart = incoming_dart(cell, ctx.darts);
    let buckler = cell.limbs.iter().find(|l| l.plated).filter(|_| idle && !surfing && (threatened || dart.is_some()));

    let ring = if winded || resetting || skirmishing && trained {
        between(RESET_RING, chance(bout.seed + 5.0))
    } else if opening || shock || skirmishing {
        PRESSING_RING
    } else {
        DUEL_RING
    };
    let strafe_seed = (ctx.time / STRAFE_SECONDS).floor() * 5.1 + cell.whim as f32 * 2.3;
    let turn = if let Some(rock) = screen {
        (cell.pos - rock.pos).dot(side).signum()
    } else if knockable && !lined_up && chance(strafe_seed + 1.0) < 0.6 {
        -off_line.signum()
    } else {
        (chance(strafe_seed) - 0.5).signum()
    };
    let strafe = side * if room(cell.pos + side * (turn * DASH_ROOM)) < 0.0 { -turn } else { turn };
    let closing = ((gap - ring) / RING_SLACK).clamp(-1.0, 1.0);
    let berth = cell.radius() + WALL_BERTH;
    let shun = walls(cell.pos, cell.y, ctx).fold(Vec2::ZERO, |sum, wall| sum + wall.out * (1.0 - wall.room / berth).max(0.0));
    let escape = |lean: f32| {
        let ways = [lean, -lean].map(|turn| rotate(-toward, turn));
        ways.into_iter().max_by(|a, b| room(cell.pos + *a * DASH_ROOM).total_cmp(&room(cell.pos + *b * DASH_ROOM))).unwrap()
    };
    let way = if committed {
        Vec2::ZERO
    } else if dash && pouncing {
        toward
    } else if dash {
        escape(if vaulting && !slipping { VAULT_LEAN } else { core::f32::consts::FRAC_PI_2 })
    } else if striking {
        toward
    } else if surfing {
        escape(SURF_LEAN)
    } else {
        (toward * closing + strafe * (1.0 - 0.4 * closing.abs()) + shun * 1.6 + compute_bomb_dodge(cell, ctx.bombs)).clamp_len(1.0)
    };

    let clumsy = (ctx.time * 1.3 + cell.whim as f32).sin() * CLUMSINESS * (1.0 - cell.skill);
    let gaze = if committed {
        Vec2::from_angle(cell.heading) * gap
    } else if surfing {
        -way * gap
    } else if let Some(limb) = buckler {
        let threat = dart.map_or(to_enemy, |d| d.pos - cell.pos);
        let swing = wrap_angle(threat.angle() - (limb.tip - cell.pos).angle());
        Vec2::from_angle(cell.heading + swing) * (cell.radius() + BUCKLER_GAP)
    } else if let Some(out) = gland.filter(|_| idle && spraying && !shooting) {
        let astray = wrap_angle(toward.angle() - out.angle());
        rotate(Vec2::from_angle(cell.heading) * gap, astray - astray.clamp(-SPRAY_CONE, SPRAY_CONE))
    } else {
        rotate(to_enemy + enemy.vel * DUEL_LEAD, clumsy)
    };
    let aim = cell.pos + gaze;
    PlayerInput {
        move_x: way.x,
        move_z: way.y,
        aim_x: aim.x,
        aim_z: aim.y,
        jet: dash,
        shock,
        parry,
        chirp: surfing || shooting,
        toxin_bomb: spraying,
        inhale: zap,
        free_move: true,
        ..PlayerInput::default()
    }
}

fn fight(cell: &PlayerCell, profile: &BodyProfile, enemy: &EnemySnapshot, ctx: &AiContext<'_>) -> Plan {
    let mind = Instinct::read(&cell.genes);
    let to_enemy = enemy.pos - cell.pos;
    let toward = to_enemy.normalized();
    let clumsy = (ctx.time * 1.3 + cell.whim as f32).sin() * CLUMSINESS * (1.0 - cell.skill);
    let intercept = to_enemy + enemy.vel * (to_enemy.len() / SWIM_SPEED).min(FURTHEST_LEAD);
    let bearing = rotate(intercept, clumsy);
    let gap = to_enemy.len() - cell.radius() - enemy.radius;
    let near = (enemy.y - cell.y).abs() < LAYER_REACH;
    let closing = (cell.vel - enemy.vel).dot(toward);
    let tangent = toward.perp() * cell.vel.dot(toward.perp()).signum();
    let alert = chance((ctx.time * 1.7).floor() * 7.3 + cell.whim as f32 * 1.9) < 0.25 + cell.skill * 0.75;
    let rested = cell.energy > mind.reserve;
    let dashing = cell.dash_cooldown <= 0.0;

    let routed = cell.hp_ratio() < mind.nerve && cell.hp_ratio() < enemy.hp_ratio;
    let helpless = near && gap < POUNCE_REACH && enemy.helplessness == 1.0;
    let barred = alert && enemy.fans.iter().any(|fan| wrap_angle(fan - (-to_enemy).angle()).abs() < FAN_ARC);
    let charged_at = alert && near && enemy.ramming && gap < RAM_ALARM && enemy.vel.dot(toward) < -4.0;
    let outgunned = near && enemy.gun && !profile.has_gun;
    let stand = if outgunned { mind.stand.min(0.0) } else { mind.stand };
    let cover = (routed && enemy.gun).then(|| shelter(cell, enemy.pos, ctx.obstacles)).flatten();
    let drawn = alert && near && enemy.gust > 0.35 && gap < 6.0 && !helpless;
    let ahead = Vec2::from_angle(cell.heading);
    let armed_side = rotate(ahead, profile.front.unwrap_or(0.0));
    let aim_on_me = Vec2::from_angle(enemy.heading).dot(-toward);
    let stared_at = aim_on_me > STARING;
    let menaced = alert && near && stared_at && enemy.coiled && !helpless && gap > SLIP_GAP && gap < mind.runup;
    let backing = routed && !(near && stared_at);
    let nose_side = toward.perp().dot(ahead).signum();
    let way = if let Some(cover) = cover {
        (cover - cell.pos).normalized()
    } else if charged_at || barred && gap < 2.0 {
        tangent - toward * 0.2
    } else if drawn {
        -toward
    } else if menaced {
        rotate(toward, nose_side * mind.orbit)
    } else if backing || gap < stand - 2.0 {
        tangent * mind.orbit - toward
    } else if gap > stand || helpless {
        let flank = if gap > 3.0 { enemy.best_weak_world_dir(cell.pos) * mind.flank } else { Vec2::ZERO };
        let weave = if outgunned && gap > WEAVE_GAP { toward.perp() * (1.2 * (ctx.time * 2.6 + cell.peer_id as f32).sin().signum()) } else { Vec2::ZERO };
        (bearing.normalized() + flank * (1.0 / to_enemy.len()) + weave).normalized()
    } else {
        tangent + toward * 0.1
    };
    let guarding = mind.shield > 0.66 || mind.shield > 0.33 && backing;
    let shown = profile.plate.filter(|_| guarding).or(profile.front.filter(|_| !backing));
    let facing = shown.filter(|_| near && !menaced && gap < mind.runup + 3.0).map(|at| wrap_angle(bearing.angle() - at));
    let window = (enemy.radius / to_enemy.len()).atan() + 0.1;
    let aimed = facing.is_none_or(|heading| wrap_angle(heading - cell.heading).abs() < window);

    let incoming = incoming_dart(cell, ctx.darts);
    let sidestep = incoming.filter(|_| alert && dashing && profile.jet_push_local != Vec2::ZERO).map(|d| {
        let side = d.vel.normalized().perp();
        side * (cell.pos - d.pos).dot(side).signum()
    });
    let sidestep = sidestep.or((charged_at && dashing).then_some(tangent));

    let rush = mind.rush * if enemy.coiled && stared_at { 1.0 - mind.patience } else { 1.0 };

    let fuel = storm_fuel(cell, ctx.bombs).filter(|_| cell.wired(Synergy::StormCloud));
    let primed = fuel.is_some();
    let ignite = near && fuel.is_some_and(|fuel| gap < storm_reach(fuel) - cell.radius() && (fuel >= mind.feast || gap < POINT_BLANK));

    let relaxed = profile.has_limb && !profile.has_gun && gap > POUNCE_REACH;
    let lead = if profile.has_gun && gap > enemy.reach { mind.lead * to_enemy.len() / DART_SPEED } else { HAND_LEAD };
    let aim = if relaxed {
        cell.pos + ahead * POUNCE_REACH
    } else if profile.has_gun {
        enemy.pos + enemy.vel * lead
    } else {
        enemy.pos + (enemy.vel - cell.vel) * lead
    };

    let engaged = |l: &Limb| {
        let root = cell.body.mount_point(l.mount);
        let turn = wrap_angle((enemy.pos - root).angle() - cell.body.mount_dir(l.mount).angle() - l.aim).abs();
        let span = (enemy.pos - root).len() - enemy.radius;
        let wound = l.punch > 0.0 || turn < 0.5 && (cell.tool_on(l).is_some() || mind.grasp > 0.5 || l.reload == 0.0);
        turn < SWIVEL && span < cell.hand_reach(l) && wound
    };
    let swat = near && cell.limbs.iter().any(engaged);
    let shoot = near && profile.has_gun && rested && gap < DART_RANGE.min(mind.strike.max(5.0));
    let coils = cell.free_coils();
    let zap = if primed { ignite } else { near && coils > 0.0 && rested && cell.shock_cooldown <= 0.0 && gap < coil_range(coils).min(mind.strike.max(3.0)) };
    let winding = cell.limbs.iter().any(|l| l.punch > 0.0 && !l.thrusting());
    let strike = winding || (swat || shoot || zap) && !barred;
    let baited = cell.organ_power(OrganKind::Vacuole) > 0.0 && (cell.hole() - enemy.pos).len() < GULP_REACH;
    let slipped = cell.inhale > mind.gulp * 0.5 && !baited;

    Plan {
        way: sidestep.unwrap_or(way),
        facing,
        aim,
        dive: match (near, backing) {
            (true, true) if cell.depth == DepthLayer::Pelagic => -1,
            (true, true) => 1,
            (false, false) if to_enemy.len() < 16.0 => if (enemy.depth as u8) < (cell.depth as u8) { -1 } else { 1 },
            _ => 0,
        },
        jet: cell.lunge < 0.0 || dashing && !menaced && (sidestep.is_some() || rested && if backing { gap < mind.bolt } else { aimed && cell.inhale == 0.0 && (helpless || gap < rush && gap > mind.stand) }),
        shock: strike,
        spray: near && gap < mind.spray && rested && !(primed && cell.energy < STORM_ENERGY),
        parry: alert && (near && closing > 4.0 && gap < enemy.reach + mind.guard * closing || incoming.is_some_and(|d| (d.pos - cell.pos).len() < 3.6)) && cell.fans().any(|fan| wrap_angle(fan - to_enemy.angle()).abs() < FAN_ARC),
        inhale: near && !slipped && (cell.inhale > 0.0 || rested && alert && baited),
        lash: cell.tongues.is_empty() && gap < mind.lash,
        pivot: near && !backing && !menaced && !profile.has_limb && gap < PIVOT_GAP && armed_side.dot(toward) < PIVOT_SIDE,
    }
}

fn shelter(cell: &PlayerCell, foe: Vec2, obstacles: &[Obstacle]) -> Option<Vec2> {
    let rocks = obstacles.iter().filter(|o| o.solid() && (o.y - cell.y).abs() < LAYER_REACH && o.radius > cell.radius() * 0.7);
    let behind = rocks.map(|o| o.pos + (o.pos - foe).normalized() * (o.radius + cell.radius() + 0.6));
    behind.filter(|at| (*at - cell.pos).len() < COVER_REACH).min_by(|a, b| (*a - cell.pos).len_sq().total_cmp(&(*b - cell.pos).len_sq()))
}

fn skirt(cell: &PlayerCell, obstacles: &[Obstacle]) -> Vec2 {
    let ahead = cell.vel.normalized();
    obstacles.iter().filter(|o| o.solid() && (o.y - cell.y).abs() < LAYER_REACH).fold(Vec2::ZERO, |steer, o| {
        let gap = cell.pos - o.pos;
        let room = gap.len() - o.radius - cell.radius();
        if room > 3.5 || ahead.dot(gap) > 0.0 {
            return steer;
        }
        let side = ahead.perp();
        steer + side * (gap.dot(side).signum() * (1.0 - room / 3.5).min(1.3))
    })
}

pub fn choose_next_upgrade(cell: &PlayerCell) -> Option<(OrganKind, f32)> {
    let afford = |kind: OrganKind, at: f32| cell.dna >= cell.price(kind, at);
    let owned = |kind: OrganKind| cell.organs.iter().any(|o| o.kind == kind);
    if let Some(kind) = cell.genome.sale.filter(|kind| !owned(*kind) && cell.organs.len() < MAX_ORGANS) {
        let at = cell.default_mount_angle(kind);
        return afford(kind, at).then_some((kind, at));
    }
    let next = wishlist(cell, BUILDS[cell.build].plan)[0];
    (afford(next.0, next.1) && cell.organs.len() < MAX_ORGANS).then_some(next)
}

pub fn wishlist(cell: &PlayerCell, plan: &[(OrganKind, f32)]) -> Vec<(OrganKind, f32)> {
    let mut wishes = plan.to_vec();
    wishes.sort_by_key(|&(kind, at)| {
        let mounted = cell.organs.iter().filter(|o| o.kind == kind && wrap_angle(o.angle_offset - at).abs() < 0.12);
        mounted.map(|o| o.level).max().unwrap_or(0)
    });
    wishes
}

pub(crate) fn weigh_pursuit(cell: &mut PlayerCell, ctx: &AiContext<'_>, elapsed: f32) {
    let provoked = cell.last_attacker_peer == cell.forsaken && cell.aggro_timer > FRESH_GRUDGE;
    cell.truce = if provoked { 0.0 } else { (cell.truce - elapsed).max(0.0) };
    let prey = select_primary_enemy(cell, ctx).filter(|_| cell.boss.is_none());
    let Some(prey) = prey else {
        (cell.quarry, cell.chase) = (0, 0.0);
        return;
    };
    if prey.peer_id != cell.quarry {
        (cell.quarry, cell.chase) = (prey.peer_id, 0.0);
    }
    let gap = prey.pos - cell.pos;
    let screened = ctx.obstacles.iter().any(|o| o.solid() && (o.y - cell.y).abs() < LAYER_REACH && segment_hits_disc(cell.pos, prey.pos, o.pos, o.radius));
    let toll = match (gap.len() > AT_GRIPS, prey.vel.dot(gap.normalized()) > FLIGHT_SPEED) {
        (true, _) if screened => SCREENED_TOLL,
        (true, _) => 1.0,
        (false, true) => TAILING_TOLL,
        (false, false) => -1.0,
    };
    cell.chase = (cell.chase + toll * elapsed).max(0.0);
    if cell.chase > CHASE_SECONDS {
        (cell.forsaken, cell.truce) = (prey.peer_id, TRUCE_SECONDS);
        (cell.quarry, cell.chase) = (0, 0.0);
    }
}

fn select_primary_enemy<'a>(cell: &PlayerCell, ctx: &'a AiContext<'a>) -> Option<&'a EnemySnapshot> {
    let mut best: Option<&'a EnemySnapshot> = None;
    let mut best_score = f32::MAX;
    let (hunt, cross) = if cell.hp_ratio() > BOLD { (HUNT_RADIUS, CROSS_LAYER_HUNT) } else { (ENGAGE_RADIUS, CROSS_LAYER_RADIUS) };

    for e in ctx.enemies {
        if e.peer_id == cell.peer_id {
            continue;
        }
        if ctx.mode == GameMode::Teams && e.team == cell.team {
            continue;
        }
        let dist = (e.pos - cell.pos).len();
        let same_depth = (e.y - cell.y).abs() <= 4.5;
        let retaliating = cell.last_attacker_peer == e.peer_id && cell.aggro_timer > 0.0;

        let spared = cell.truce > 0.0 && cell.forsaken == e.peer_id;
        if (e.hidden && dist > 5.0) || (e.newborn && !retaliating) || spared {
            continue;
        }
        let max_range = if cell.boss.is_some() {
            32.0
        } else if retaliating || cell.quarry == e.peer_id {
            TETHER
        } else if same_depth {
            hunt
        } else {
            cross
        };
        if dist > max_range {
            continue;
        }

        let mut score = dist;
        if !same_depth {
            score += 9.0;
        }
        if retaliating {
            score -= 10.0;
        }
        if e.hp_ratio < 0.50 {
            score -= 5.0;
        }
        if score < best_score {
            best_score = score;
            best = Some(e);
        }
    }
    best
}

fn select_forage_direction(cell: &PlayerCell, ctx: &AiContext<'_>) -> Vec2 {
    let mut best_target: Option<Vec2> = None;
    let mut best_score = f32::MAX;

    for pk in ctx.pickups {
        if !pk.active || pk.captor != 0 || (pk.y - cell.y).abs() > 4.5 {
            continue;
        }
        let d = (pk.pos - cell.pos).len();
        if d > 24.0 {
            continue;
        }
        let bonus = match pk.kind {
            PickupKind::TornOrgan => -8.0,
            PickupKind::Biomass | PickupKind::Flesh => -3.0,
        };
        let score = d + bonus;
        if score < best_score {
            best_score = score;
            best_target = Some(pk.pos);
        }
    }

    for pr in ctx.primitives {
        if !pr.active || pr.captor != 0 || (pr.y - cell.y).abs() > 4.5 {
            continue;
        }
        if pr.species == PrimitiveSpecies::PlayerClone && pr.owner_peer == cell.peer_id {
            continue;
        }
        let d = (pr.pos - cell.pos).len();
        if d > 22.0 {
            continue;
        }
        let bonus = match pr.species {
            PrimitiveSpecies::Scavenger => -6.0,
            PrimitiveSpecies::Flagellate => -3.0,
            PrimitiveSpecies::Photocyte => -2.0,
            PrimitiveSpecies::Parasite => 4.0,
            PrimitiveSpecies::PlayerClone => 2.0,
        };
        let score = d + bonus;
        if score < best_score {
            best_score = score;
            best_target = Some(pr.pos);
        }
    }

    if let Some(pos) = best_target {
        (pos - cell.pos).normalized()
    } else {
        let patrol_ang = ctx.time * 0.24 + cell.whim as f32 * 2.1;
        let patrol_pt = Vec2::from_angle(patrol_ang) * (ctx.arena_radius * 0.58);
        (patrol_pt - cell.pos).normalized()
    }
}

fn compute_bomb_dodge(cell: &PlayerCell, bombs: &[SporeBomb]) -> Vec2 {
    let mut dodge = Vec2::ZERO;
    for b in bombs {
        if !b.active || b.owner_peer == cell.peer_id || (b.y - cell.y).abs() > 4.2 {
            continue;
        }
        let rel = cell.pos - b.pos;
        let dist = rel.len();
        let avoid_r = b.radius + cell.radius() + 2.4;
        if dist < avoid_r && dist > 0.01 {
            dodge += rel * ((avoid_r - dist) / (avoid_r * dist));
        }
    }
    dodge
}

fn compute_wall_avoidance(pos: Vec2, arena_radius: f32) -> Vec2 {
    let r = pos.len();
    let margin = (arena_radius - 8.0).max(8.0);
    if r > margin {
        -pos.normalized() * ((r - margin) / 6.0).min(1.5)
    } else {
        Vec2::ZERO
    }
}

pub fn steer(heading: f32, spin: f32, goal: f32) -> f32 {
    (wrap_angle(goal - heading) * 1.7 - spin * 0.06).clamp(-1.0, 1.0)
}

fn throttle_toward(heading: f32, way: Vec2) -> f32 {
    match Vec2::from_angle(heading).dot(way) {
        align if align > 0.2 => -1.0,
        align if align < -0.55 => 0.5,
        _ => -0.35,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WorldSim;

    fn decide(me: &PlayerCell, rival: &PlayerCell) -> (PlayerInput, f32) {
        let ctx = AiContext {
            time: 10.0,
            mode: GameMode::Ffa,
            phase: MatchPhase::PlanktonRush,
            arena_radius: 56.0,
            enemies: &[EnemySnapshot::from_cell(rival)],
            pickups: &[],
            primitives: &[],
            bombs: &[],
            darts: &[],
            obstacles: &[],
        };
        let (input, helm) = decide_input(me, &ctx);
        (input, helm.unwrap())
    }

    fn pair(build: &crate::builds::Build, bearing: f32, distance: f32) -> (PlayerCell, PlayerCell) {
        let mut me = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
        (me.genes, me.organs) = (build.genes, vec![OrganSlot::new(OrganKind::Spike, 1, 0.0), OrganSlot::new(OrganKind::Flagellum, 1, core::f32::consts::PI)]);
        let mut rival = PlayerCell::new(1, false, 1, Vec2::from_angle(bearing) * distance, DepthLayer::Pelagic);
        rival.infancy = 0.0;
        (me, rival)
    }

    fn bouts(gap: f32, stage: impl Fn(&mut PlayerCell, &mut PlayerCell)) -> Vec<PlayerInput> {
        let mut me = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
        let mut rival = PlayerCell::new(1, false, 1, Vec2::new(gap, 0.0), DepthLayer::Pelagic);
        rival.heading = core::f32::consts::PI;
        stage(&mut me, &mut rival);
        bouts_amid(&me, &rival, &[], &[])
    }

    fn bouts_amid(me: &PlayerCell, rival: &PlayerCell, bombs: &[SporeBomb], obstacles: &[Obstacle]) -> Vec<PlayerInput> {
        let enemies = [EnemySnapshot::from_cell(rival)];
        let moment = |i: i32| AiContext {
            time: i as f32 * 0.183,
            mode: GameMode::Duel,
            phase: MatchPhase::Escalation,
            arena_radius: 22.0,
            enemies: &enemies,
            pickups: &[],
            primitives: &[],
            bombs,
            darts: &[],
            obstacles,
        };
        (0..4000).map(|i| decide_input(me, &moment(i)).0).collect()
    }

    fn share(inputs: &[PlayerInput], wanted: impl Fn(&PlayerInput) -> bool) -> f32 {
        inputs.iter().filter(|i| wanted(i)).count() as f32 / inputs.len() as f32
    }

    #[test]
    fn a_duelist_circles_both_ways_with_its_nose_on_the_rival() {
        let inputs = bouts(6.0, |_, _| {});
        assert!(inputs.iter().all(|i| i.free_move && i.aim_x > 5.0 && i.aim_z.abs() < 1.5 && Vec2::new(i.move_x, i.move_z).len() < 1.001));
        let (left, right) = (share(&inputs, |i| i.move_z > 0.5), share(&inputs, |i| i.move_z < -0.5));
        assert!(left > 0.3 && right > 0.3, "left {left} right {right}");
    }

    #[test]
    fn a_duelist_aims_where_its_rival_is_and_never_ahead_of_a_dash() {
        let aims = |drift: f32| bouts(6.0, |_, rival| rival.vel = Vec2::new(0.0, drift)).iter().map(|i| (i.aim_x, i.aim_z)).collect::<Vec<_>>();
        assert!(aims(25.0) == aims(0.0) && aims(-25.0) == aims(0.0));
    }

    #[test]
    fn a_duelist_leaves_breathing_room_between_attacks() {
        let inputs = bouts(6.0, |_, _| {});
        let attacks = inputs.windows(2).filter(|pair| pair[1].shock && !pair[0].shock).count();
        let pause = inputs.len() as f32 * 0.183 / attacks as f32;
        assert!((1.85..3.5).contains(&pause), "attacks every {pause} s");
    }

    #[test]
    fn a_duelist_parries_and_slips_only_some_of_the_telegraphed_lunges() {
        let inputs = bouts(5.0, |_, rival| (rival.lunge, rival.vel) = (0.3, Vec2::new(-25.0, 0.0)));
        let (parried, slipped) = (share(&inputs, |i| i.parry), share(&inputs, |i| i.jet));
        assert!((0.09..0.19).contains(&parried) && (0.13..0.23).contains(&slipped), "parried {parried} slipped {slipped}");
        assert!(inputs.iter().filter(|i| i.jet).all(|i| i.move_x.abs() < 1e-3 && i.move_z.abs() > 0.99), "a slip must go sideways");
        let calm = bouts(5.0, |_, _| {});
        assert_eq!(share(&calm, |i| i.parry || i.jet), 0.0, "nothing to answer");
    }

    #[test]
    fn a_duelist_never_holds_a_full_charge_and_sometimes_fakes_it() {
        let inputs = bouts(6.0, |me, _| me.charge = LUNGE_CHARGE.1);
        assert!(inputs.iter().all(|i| i.jet || !i.shock));
        let faked = share(&inputs, |i| i.jet);
        assert!((0.1..0.3).contains(&faked), "faked {faked}");
        let started = share(&bouts(6.0, |_, _| {}), |i| i.shock);
        assert!(started > 0.12, "started {started}");
        assert_eq!(share(&bouts(6.0, |me, _| me.energy = WINDED - 1.0), |i| i.shock), 0.0);
    }

    #[test]
    fn a_coiled_duelist_never_follows_a_rival_that_dashes_sideways() {
        let coiled = |charge: f32| bouts(6.0, |me, rival| (me.heading, me.charge, rival.pos, rival.vel) = (0.0, charge, Vec2::new(4.0, 5.0), Vec2::new(0.0, 25.0)));
        let nose = Vec2::from_angle(0.0);
        assert!(coiled(0.35).iter().all(|i| Vec2::new(i.aim_x, i.aim_z).normalized() == nose && (i.move_x, i.move_z) == (0.0, 0.0)));
        assert!(coiled(COMMIT_CHARGE).iter().all(|i| Vec2::new(i.aim_x, i.aim_z).normalized().dot(nose) < 0.9), "a green charge still tracks");
    }

    #[test]
    fn neighbouring_duelists_never_share_a_rhythm() {
        for peer in -200..200 {
            let (own, next) = (Bout::seconds(peer), Bout::seconds(peer + 1));
            assert!((BOUT_SECONDS.0..BOUT_SECONDS.1).contains(&own) && (own - next).abs() > 0.2, "{peer}: {own} against {next}");
        }
    }

    #[test]
    fn a_duelist_flinches_at_a_ripe_charge_but_not_at_a_green_or_distant_one() {
        let flinched = |gap: f32, charge: f32| share(&bouts(gap, |_, rival| rival.charge = charge), |i| i.parry || i.jet);
        assert!((0.24..0.4).contains(&flinched(7.0, 0.7)), "flinched {}", flinched(7.0, 0.7));
        assert_eq!((flinched(7.0, 0.5), flinched(BRACE_GAP + 0.1, 0.7)), (0.0, 0.0));
    }

    #[test]
    fn a_duelist_backs_off_after_every_exchange_before_striking_again() {
        let struck = |me: &mut PlayerCell| me.lunge_cooldown = 0.3;
        let dashed = |me: &mut PlayerCell| me.dash_cooldown = 0.6;
        let wounded = |me: &mut PlayerCell| me.aggro_timer = 7.0;
        for exchange in [struck, dashed, wounded] as [fn(&mut PlayerCell); 3] {
            let inputs = bouts(5.0, |me, _| exchange(me));
            assert!(inputs.iter().all(|i| i.move_x < -0.4 && !i.shock));
        }
        let vaulted = share(&bouts(5.0, |me, _| struck(me)), |i| i.jet);
        assert!((0.15..0.3).contains(&vaulted), "vaulted {vaulted}");
    }

    #[test]
    fn a_duelist_punishes_every_stun_at_once() {
        let stunned = |gap: f32| bouts(gap, |_, rival| rival.stun = 0.3);
        assert_eq!(share(&stunned(6.0), |i| i.shock && i.move_x > 0.0), 1.0);
        assert_eq!(share(&stunned(11.0), |i| i.jet && i.move_x > 0.99), 1.0);
    }

    fn graft(cell: &mut PlayerCell, organs: &[(OrganKind, f32)]) {
        cell.organs.extend(organs.iter().map(|&(kind, at)| OrganSlot::new(kind, 1, at)));
        cell.recompute_derived();
        cell.regrow_body();
    }

    fn disarm(cell: &mut PlayerCell) {
        cell.organs.retain(|o| !o.kind.is_blade());
    }

    #[test]
    fn a_duelist_never_strikes_into_a_raised_parry() {
        let parrying = |rival: &mut PlayerCell| rival.parry = 0.2;
        let ripe = bouts(6.0, |me, rival| (me.charge, _) = (LUNGE_CHARGE.1, parrying(rival)));
        assert!(ripe.iter().all(|i| i.shock), "a ripe charge must be held or feinted away, never released");
        let calm = share(&bouts(6.0, |_, _| {}), |i| i.shock);
        assert_eq!(share(&bouts(6.0, |_, rival| parrying(rival)), |i| i.shock), calm, "a parry is not an opening");
        assert_eq!(share(&bouts(11.0, |_, rival| parrying(rival)), |i| i.jet), 0.0, "nobody pounces on a parry");
        let turned_away = bouts(6.0, |me, rival| (me.charge, rival.heading, _) = (LUNGE_CHARGE.1, 0.0, parrying(rival)));
        assert!(share(&turned_away, |i| !i.shock) > 0.7, "a parry facing elsewhere guards nothing");
    }

    #[test]
    fn a_duelist_shoots_only_from_afar_and_never_through_cover_or_a_parry() {
        let shots = |gap: f32, stage: fn(&mut PlayerCell, &mut PlayerCell)| {
            share(&bouts(gap, |me, rival| (graft(me, &[(OrganKind::Needler, 0.48)]), stage(me, rival)).0), |i| i.chirp)
        };
        assert_eq!(shots(11.0, |_, _| {}), 1.0);
        assert_eq!([shots(4.0, |_, _| {}), shots(15.0, |_, _| {})], [0.0; 2]);
        assert_eq!(shots(11.0, |_, rival| rival.parry = 0.2), 0.0);
        assert_eq!(shots(11.0, |me, _| me.energy = WINDED), 0.0);
        assert_eq!(share(&bouts(9.0, |_, _| {}), |i| i.chirp || i.toxin_bomb || i.inhale), 0.0, "a bare duelist has nothing to fire");
        let (mut me, rival) = (PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic), PlayerCell::new(1, false, 1, Vec2::new(9.0, 0.0), DepthLayer::Pelagic));
        graft(&mut me, &[(OrganKind::Needler, 0.48)]);
        let rock = Obstacle::new(crate::terrain::ObstacleKind::Grain, Vec2::new(4.5, 0.0), 0.0, 1.5, 0.5);
        assert_eq!(share(&bouts_amid(&me, &rival, &[], &[rock]), |i| i.chirp), 0.0);
    }

    #[test]
    fn a_duelist_surfs_its_recoil_out_of_a_lunge() {
        let inputs = bouts(5.0, |me, rival| (graft(me, &[(OrganKind::Needler, 0.48)]), (rival.lunge, rival.vel) = (0.3, Vec2::new(-25.0, 0.0))).0);
        assert!(inputs.iter().all(|i| !(i.chirp && (i.parry || i.jet))));
        let surfed: Vec<_> = inputs.iter().filter(|i| i.chirp).collect();
        assert!(surfed.len() > inputs.len() / 10, "surfed {} of {}", surfed.len(), inputs.len());
        for i in surfed {
            let (shot, way) = (Vec2::new(i.aim_x, i.aim_z).normalized(), Vec2::new(i.move_x, i.move_z));
            assert!(shot.dot(way) < -0.99 && way.x < -0.5 && way.y.abs() > 0.5, "recoil must carry it back and off the line");
        }
    }

    #[test]
    fn a_duelist_sprays_acid_up_close_and_spends_more_on_armor() {
        let sprayed = |gap: f32, energy: f32, plated: bool| {
            let stage = |me: &mut PlayerCell, rival: &mut PlayerCell| {
                graft(me, &[(OrganKind::Toxin, 1.7)]);
                graft(rival, if plated { &[(OrganKind::Armor, 1.25)] } else { &[] });
                me.energy = energy;
            };
            share(&bouts(gap, stage), |i| i.toxin_bomb)
        };
        assert_eq!([sprayed(5.0, 100.0, false), sprayed(5.0, 40.0, true)], [1.0; 2]);
        assert_eq!([sprayed(7.0, 100.0, true), sprayed(5.0, 40.0, false), sprayed(5.0, WINDED, true)], [0.0; 3]);
    }

    #[test]
    fn a_duelist_fires_its_coil_in_reach_and_lights_only_storms_that_catch_the_rival() {
        let zapped = |gap: f32, puffs: usize, health: f32| {
            let mut me = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
            graft(&mut me, &[(OrganKind::Shock, 0.95)]);
            me.hp = me.max_hp * health;
            let rival = PlayerCell::new(1, false, 1, Vec2::new(gap, 0.0), DepthLayer::Pelagic);
            let puff = SporeBomb { active: true, owner_peer: -100, pos: Vec2::new(1.5, 0.0), y: 0.0, vel: Vec2::ZERO, radius: 1.0, max_radius: 1.5, damage: 1.0, ttl: 4.0, max_ttl: 5.0 };
            share(&bouts_amid(&me, &rival, &vec![puff; puffs], &[]), |i| i.inhale)
        };
        assert_eq!([zapped(4.5, 0, 1.0), zapped(5.0, STORM_MIN_PUFFS, 1.0)], [1.0; 2]);
        assert_eq!([zapped(9.0, 0, 1.0), zapped(9.0, STORM_MIN_PUFFS, 1.0), zapped(5.0, STORM_MIN_PUFFS, 0.3)], [0.0; 3]);
    }

    #[test]
    fn a_threatened_duelist_brings_its_buckler_into_the_line_of_attack() {
        let mut sim = WorldSim::new(5, GameMode::Duel);
        sim.add_player(1, false, 1);
        let me = &mut sim.players[0];
        (me.pos, me.heading, me.grace) = (Vec2::ZERO, 0.0, 0.0);
        graft(me, &[(OrganKind::Limb, 1.2), (OrganKind::Armor, 1.2)]);
        let rival = PlayerCell { charge: 0.7, heading: core::f32::consts::PI, ..PlayerCell::new(2, false, 2, Vec2::new(7.0, 0.0), DepthLayer::Pelagic) };
        let off_line = |sim: &WorldSim| wrap_angle((sim.players[0].limbs[0].tip - sim.players[0].pos).angle() - (rival.pos - sim.players[0].pos).angle()).abs();
        let before = off_line(&sim);
        for _ in 0..90 {
            let guard = bouts_amid(&sim.players[0], &rival, &[], &[]).into_iter().find(|i| !i.parry && !i.jet && !i.shock).unwrap();
            sim.set_player_input(1, PlayerInput { aim_x: guard.aim_x, aim_z: guard.aim_z, free_move: true, ..PlayerInput::default() });
            sim.step(1.0 / 60.0);
        }
        assert!(off_line(&sim) < 0.2 && before > 0.6, "the plate stayed {:.2} rad off, from {before:.2}", off_line(&sim));
    }

    #[test]
    fn a_duelist_that_lost_its_blade_fights_with_what_is_left() {
        let spare = |organs: &'static [(OrganKind, f32)]| move |me: &mut PlayerCell, _: &mut PlayerCell| (graft(me, organs), disarm(me)).0;
        let armed = share(&bouts(6.0, |_, _| {}), |i| i.shock);
        let gunner = bouts(6.0, spare(&[(OrganKind::Needler, 0.48)]));
        assert_eq!((share(&gunner, |i| i.shock), share(&gunner, |i| i.chirp && i.move_x < 0.0)), (0.0, 1.0), "a gunner keeps its distance and fires");
        let sprayer = bouts(6.0, spare(&[(OrganKind::Toxin, 1.7), (OrganKind::Shock, -0.95)]));
        assert!(sprayer.iter().all(|i| i.toxin_bomb && i.inhale && !i.shock && i.move_x > 0.0), "a sprayer closes in");
        assert_eq!(share(&bouts(6.0, |me, _| disarm(me)), |i| i.shock), armed, "with nothing left it still body slams");
        let cornered = bouts_amid(
            &{ let mut me = PlayerCell::new(-100, true, 2, Vec2::new(12.0, 0.0), DepthLayer::Pelagic); spare(&[(OrganKind::Needler, 0.48)])(&mut me, &mut PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic)); me },
            &PlayerCell::new(1, false, 1, Vec2::new(18.0, 0.0), DepthLayer::Pelagic),
            &[],
            &[],
        );
        assert!(share(&cornered, |i| i.shock) > 0.12, "a rival against the wall gets slammed into it");
    }

    #[test]
    fn no_bot_turns_its_back_on_a_rival_that_stares_at_it_however_wounded() {
        let mut rng = Rng::new(31);
        for build in BUILDS.iter().flat_map(|b| core::iter::repeat_n(b, 40)) {
            let bearing = rng.range(-3.1, 3.1);
            let (mut me, mut rival) = pair(build, bearing, rng.range(3.0, 11.0));
            (me.hp, me.heading) = (me.max_hp * rng.range(0.02, 1.0), rng.range(-3.1, 3.1));
            rival.heading = wrap_angle(bearing + core::f32::consts::PI + rng.range(-0.5, 0.5));
            let shown = wrap_angle(decide(&me, &rival).1 - bearing).abs();
            assert!(shown < 1.75, "{} at {:.2} health turns {shown:.2} rad away from a rival {:.1} off", build.name, me.hp_ratio(), rival.pos.len());
        }
    }

    #[test]
    fn a_bot_beside_its_rival_stops_paddling_until_its_blade_points_at_him() {
        for build in &BUILDS {
            let (mut me, mut rival) = pair(build, 0.0, 3.4);
            (me.heading, rival.heading) = (1.6, 1.6);
            assert!(decide(&me, &rival).0.move_z >= 0.0, "{} swims past instead of turning", build.name);
        }
    }

    #[test]
    fn only_a_rival_with_a_blade_makes_a_bot_slip_aside() {
        for build in &BUILDS {
            let (me, mut rival) = pair(build, 0.0, 3.4);
            rival.heading = core::f32::consts::PI;
            rival.organs = vec![OrganSlot::new(OrganKind::Needler, 1, 0.0), OrganSlot::new(OrganKind::Flagellum, 1, core::f32::consts::PI)];
            let (input, helm) = decide(&me, &rival);
            assert!(input.move_z < 0.0 && helm.abs() < 0.8, "{} hesitates in front of a gunner: helm {helm:.2}, stroke {:.1}", build.name, input.move_z);
        }
    }

    #[test]
    fn low_hp_cell_flees_and_changes_depth() {
        let mut wounded = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
        wounded.hp = wounded.max_hp * 0.25;
        wounded.heading = core::f32::consts::PI;

        let mut predator = PlayerCell::new(1, false, 1, Vec2::new(8.0, 0.0), DepthLayer::Pelagic);
        predator.infancy = 0.0;

        let (input, _) = decide(&wounded, &predator);
        assert!(input.move_z < -0.5, "Wounded cell facing away from predator should thrust forward to escape!");
        assert_ne!(input.depth_delta, 0, "Wounded cell should shift depth layer to break pursuit!");
    }

    #[test]
    fn flanker_targets_unarmored_side_of_shielded_enemy() {
        let mut target = PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic);
        target.infancy = 0.0;
        target.heading = 0.0;
        target.attach_or_upgrade_organ(OrganKind::Armor, core::f32::consts::FRAC_PI_2);
        let snap = EnemySnapshot::from_cell(&target);
        // Right side (+Y) is armored; best weak direction must NOT point into +Y armor!
        let weak = snap.best_weak_world_dir(Vec2::new(2.0, 8.0));
        assert!(weak.y < 0.35, "Expected weak dir to avoid +Y armor, got {:?}", weak);
    }

    #[test]
    fn a_bot_grows_exactly_the_build_it_prefers() {
        for (index, build) in BUILDS.iter().enumerate() {
            let mut sim = WorldSim::new(42, GameMode::Ffa);
            sim.add_player(-100, true, 1);
            sim.adopt_build(-100, index, 2);
            let bot = &mut sim.players[0];
            bot.dna = 1000.0;
            for _ in build.plan {
                if let Some((kind, at)) = choose_next_upgrade(bot) {
                    assert!(bot.attach_or_upgrade_organ(kind, at));
                }
            }
            let complete = build.plan.iter().all(|(kind, at)| bot.organs.iter().any(|o| o.kind == *kind && wrap_angle(o.angle_offset - at).abs() < 0.01));
            assert!(complete, "{} ended up as {:?}", build.name, bot.organs.iter().map(|o| o.kind).collect::<Vec<_>>());
        }
    }
}
