use crate::body::{rotate, segment_hits_disc};
use crate::builds::BUILDS;
use crate::combat::{coil_range, storm_reach, Dart, DART_ENERGY, DART_RANGE, LAYER_REACH, STORM_GATHER, STORM_MIN_PUFFS, STORM_SPARK};
use crate::hit::FAN_ARC;
use crate::terrain::Obstacle;
use crate::types::*;
use crate::world::{wrap_angle, Pickup, PlayerCell, Primitive, SporeBomb};

const SIGHT: f32 = 12.5;
const BOSS_SIGHT: f32 = 32.0;
const AMBUSH_SIGHT: f32 = 5.0;
const JUKE_ODDS: f32 = 0.45;
const JUKE_SECONDS: f32 = 3.0;
const AT_GRIPS: f32 = 7.0;
const FLIGHT_SPEED: f32 = 2.5;
const CHASE_SECONDS: f32 = 5.0;
const TAILING_TOLL: f32 = 0.7;
const SCREENED_TOLL: f32 = 3.0;
const TRUCE_SECONDS: f32 = 9.0;
const FRESH_GRUDGE: f32 = 6.5;
const DEEP_WOUND: f32 = 0.35;
const FLEE_WOUND: f32 = 0.50;
const FLEE_PACE: f32 = 0.95;
const FLEE_SPAN: f32 = 12.0;
const FLEE_TURNS: [f32; 5] = [0.0, 0.8, -0.8, 1.6, -1.6];
const PANIC_GAP: f32 = 8.5;
const COVER_REACH: f32 = 22.0;
const COVER_MARGIN: f32 = 1.5;
const SLINK_PACE: f32 = 0.35;
const PAST_RIVAL: f32 = -0.3;
const REMEDY_REACH: f32 = 14.0;
const FORAGE_REACH: f32 = 24.0;
const FEAST_REACH: f32 = 34.0;
const FEAST_VALUE: f32 = 8.0;
const FEAST_SPREAD: f32 = 4.0;
const FEAST_COURSES: usize = 4;
const FORAGE_PACE: f32 = 0.75;
const FORAGE_GAZE: f32 = 5.0;
const DETOUR_LEAN: f32 = 1.5;
const PATROL_RING: f32 = 0.58;
const PATROL_PACE: f32 = 0.24;
const BOT_MAX_LEVEL: u8 = 1;
const FANCY: f32 = 0.4;
pub(crate) const HUMAN_LATENCY: usize = 13;
const CLUMSINESS: f32 = 0.72;
const STARING: f32 = 0.8;

const BOT_COMBAT_PACE: f32 = 0.68;
const BOUT_SECONDS: (f32, f32) = (3.4, 5.0);
const GOLDEN: f32 = 0.618_034;
const BOUT_STAGGER: f32 = 0.35;
const OPENING_BEAT: f32 = 0.55;
const VOLLEY_BEAT: f32 = OPENING_BEAT * 1.4;
const JAB_CHARGE: f32 = 0.1;
const LUNGE_CHARGE: (f32, f32) = (0.25, 0.60);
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
const SLIP_ODDS: f32 = 0.05;
const VAULT_ODDS: f32 = 0.08;
const VAULT_GAP: f32 = 5.5;
const VAULT_LEAN: f32 = 0.5;
const DUEL_LEAD: f32 = 0.0;
const DASH_ROOM: f32 = 4.5;
const WALL_BERTH: f32 = 2.5;
const WALL_PUSH: f32 = 1.6;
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

impl PlayerCell {
    pub fn build_name(&self) -> &'static str {
        BUILDS[self.build].name
    }

    fn mounts(&self, kind: OrganKind) -> impl Iterator<Item = Vec2> + '_ {
        (0..self.organs.len()).filter(move |&slot| self.organs[slot].kind == kind).map(|slot| self.socket(slot).out)
    }
}

#[derive(Clone, Debug)]
pub struct EnemySnapshot {
    pub peer_id: i32,
    pub team: u8,
    pub pos: Vec2,
    pub vel: Vec2,
    pub y: f32,
    pub heading: f32,
    pub armor_angles: Vec<f32>,
    pub newborn: bool,
    pub hidden: bool,
    pub fans: Vec<f32>,
    pub helplessness: f32,
    pub charge: f32,
    pub lunge: f32,
    pub radius: f32,
}

impl EnemySnapshot {
    pub fn from_cell(cell: &PlayerCell) -> Self {
        Self {
            peer_id: cell.peer_id,
            team: cell.team,
            pos: cell.pos,
            vel: cell.vel,
            y: cell.y,
            heading: cell.heading,
            armor_angles: cell.organs.iter().filter(|o| o.kind == OrganKind::Armor).map(|o| o.angle_offset).collect(),
            newborn: cell.infancy > 0.0,
            hidden: cell.hidden,
            fans: if cell.parry > 0.0 { cell.fans().collect() } else { Vec::new() },
            helplessness: cell.helplessness(),
            charge: cell.charge,
            lunge: cell.lunge,
            radius: cell.radius(),
        }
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

pub fn decide_input(cell: &PlayerCell, ctx: &AiContext<'_>) -> (PlayerInput, Option<f32>) {
    let enemy = nearest_enemy(cell, ctx);
    let maimed = cell.body.max_wound() > DEEP_WOUND && cell.charge == 0.0;
    let remedy = maimed.then(|| nearest_remedy(cell, REMEDY_REACH, ctx)).flatten();
    let routed = ctx.mode != GameMode::Duel && cell.boss.is_none() && cell.charge == 0.0 && cell.body.max_wound() >= FLEE_WOUND;
    let act = match enemy {
        Some(rival) if routed => flee(cell, rival, ctx),
        Some(rival) if remedy.is_none() => duel(cell, rival, ctx),
        _ => swim(cell, remedy.or_else(|| forage(cell, ctx)).unwrap_or_else(|| patrol(cell, ctx)), ctx),
    };
    let input = PlayerInput {
        absorb: cell.genome.offer.is_some_and(|m| {
            let useful = m.organ().is_none_or(|kind| cell.organs.iter().any(|o| o.kind == kind));
            useful || chance(cell.whim as f32 + m as u8 as f32) < FANCY
        }),
        free_move: true,
        ..act
    };
    (input, None)
}

fn nearest_enemy<'a>(cell: &PlayerCell, ctx: &AiContext<'a>) -> Option<&'a EnemySnapshot> {
    let sight = if cell.boss.is_some() { BOSS_SIGHT } else { SIGHT };
    let distance = |e: &EnemySnapshot| (e.pos - cell.pos).len();
    let fair = |e: &EnemySnapshot| {
        let friendly = ctx.mode == GameMode::Teams && e.team == cell.team;
        let retaliating = cell.last_attacker_peer == e.peer_id && cell.aggro_timer > 0.0;
        let spared = cell.truce > 0.0 && cell.forsaken == e.peer_id;
        let tracked = cell.quarry == e.peer_id || retaliating;
        let juke_roll = chance(cell.whim as f32 * 3.1 + e.peer_id as f32 * 1.7 + (ctx.time / JUKE_SECONDS).floor() * 5.3);
        let unseen = e.hidden && !cell.hidden && distance(e) > AMBUSH_SIGHT && (!tracked || juke_roll < JUKE_ODDS);
        !friendly && !spared && !unseen && (!e.newborn || retaliating) && distance(e) < sight
    };
    let rivals = ctx.enemies.iter().filter(|e| e.peer_id != cell.peer_id && (ctx.mode == GameMode::Duel || fair(e)));
    rivals.min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

fn nearest_spot(cell: &PlayerCell, reach: f32, spots: impl Iterator<Item = (Vec2, f32)>) -> Option<Vec2> {
    let distance = |at: &Vec2| (*at - cell.pos).len();
    let level = spots.filter(|(_, y)| (y - cell.y).abs() < LAYER_REACH).map(|(at, _)| at);
    level.filter(|at| distance(at) < reach).min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

fn loose_pickups<'a>(ctx: &AiContext<'a>, wanted: impl Fn(&Pickup) -> bool + 'a) -> impl Iterator<Item = (Vec2, f32)> + 'a {
    ctx.pickups.iter().filter(move |k| k.active && k.captor == 0 && wanted(k)).map(|k| (k.pos, k.y))
}

fn nearest_remedy(cell: &PlayerCell, reach: f32, ctx: &AiContext<'_>) -> Option<Vec2> {
    nearest_spot(cell, reach, loose_pickups(ctx, |k| k.kind == PickupKind::Heal))
}

fn forage(cell: &PlayerCell, ctx: &AiContext<'_>) -> Option<Vec2> {
    let wounded = cell.body.max_wound() > 0.0;
    let remedy = wounded.then(|| nearest_remedy(cell, FORAGE_REACH, ctx)).flatten();
    let rich = |k: &Pickup| k.kind == PickupKind::Biomass && k.value >= FEAST_VALUE;
    let heaped = |k: &Pickup| rich(k) && loose_pickups(ctx, rich).filter(|(at, _)| (*at - k.pos).len() < FEAST_SPREAD).count() >= FEAST_COURSES;
    let feast = nearest_spot(cell, FEAST_REACH, loose_pickups(ctx, heaped)).or_else(|| nearest_spot(cell, FEAST_REACH, loose_pickups(ctx, rich)));
    remedy.or(feast).or_else(|| {
        let scraps = loose_pickups(ctx, |k| matches!(k.kind, PickupKind::Flesh | PickupKind::Biomass));
        let edible = |species: PrimitiveSpecies| !matches!(species, PrimitiveSpecies::Parasite | PrimitiveSpecies::PlayerClone);
        let prey = ctx.primitives.iter().filter(|m| m.active && m.captor == 0 && edible(m.species));
        nearest_spot(cell, FORAGE_REACH, scraps.chain(prey.map(|m| (m.pos, m.y))))
    })
}

fn patrol(cell: &PlayerCell, ctx: &AiContext<'_>) -> Vec2 {
    Vec2::from_angle(ctx.time * PATROL_PACE + cell.whim as f32 * 2.1) * (ctx.arena_radius * PATROL_RING)
}

fn swim(cell: &PlayerCell, goal: Vec2, ctx: &AiContext<'_>) -> PlayerInput {
    let toward = (goal - cell.pos).normalized();
    let way = (toward + detour(cell, goal, ctx) + compute_bomb_dodge(cell, ctx.bombs)).clamp_len(1.0) * FORAGE_PACE;
    let gaze = cell.pos + way.normalized() * FORAGE_GAZE;
    PlayerInput { move_x: way.x, move_z: way.y, aim_x: gaze.x, aim_z: gaze.y, ..PlayerInput::default() }
}

fn refuge(cell: &PlayerCell, enemy: &EnemySnapshot, ctx: &AiContext<'_>) -> Option<Vec2> {
    let to_enemy = enemy.pos - cell.pos;
    let (toward, found) = (to_enemy.normalized(), to_enemy.len() <= AMBUSH_SIGHT);
    let away = |least: f32| move |(at, _): &(Vec2, f32)| (*at - cell.pos).normalized().dot(-toward) > least;
    let grass = |least: f32| {
        let thickets = ctx.obstacles.iter().filter(move |o| !o.solid() && !(found && (o.pos - cell.pos).len() < o.radius));
        nearest_spot(cell, COVER_REACH, thickets.map(|o| (o.pos, o.y)).filter(away(least)))
    };
    let remedies = loose_pickups(ctx, |k| k.kind == PickupKind::Heal).filter(away(PAST_RIVAL));
    nearest_spot(cell, REMEDY_REACH, remedies).or_else(|| grass(0.0)).or_else(|| grass(PAST_RIVAL))
}

fn flee(cell: &PlayerCell, enemy: &EnemySnapshot, ctx: &AiContext<'_>) -> PlayerInput {
    let to_enemy = enemy.pos - cell.pos;
    let (gap, toward) = (to_enemy.len(), to_enemy.normalized());
    let sneaking = cell.hidden && gap > AMBUSH_SIGHT;
    let way = if sneaking {
        let ahead = cell.pos - toward * COVER_MARGIN;
        let covered = ctx.obstacles.iter().any(|o| !o.solid() && (o.y - cell.y).abs() < LAYER_REACH && (o.pos - ahead).len() < o.radius);
        if covered { -toward * SLINK_PACE } else { Vec2::ZERO }
    } else {
        let goal = refuge(cell, enemy, ctx).unwrap_or_else(|| {
            let open = |course: &Vec2| nearest_wall(cell.pos + *course * DASH_ROOM, cell.y, ctx).room > cell.radius();
            cell.pos + FLEE_TURNS.map(|turn| rotate(-toward, turn)).into_iter().find(open).unwrap_or(-toward) * FLEE_SPAN
        });
        let course = (goal - cell.pos).normalized() + detour(cell, goal, ctx) + shun(cell, ctx) + compute_bomb_dodge(cell, ctx.bombs);
        course.normalized() * FLEE_PACE
    };
    let panicking = !sneaking && gap < PANIC_GAP;
    let closing = (enemy.vel - cell.vel).dot(-toward) > 0.0;
    let gland = cell.mounts(OrganKind::Toxin).next();
    let parting = gland.filter(|_| panicking && cell.energy > WINDED && Bout::read(cell, ctx.time).volleying());
    let gaze = parting.map_or(if sneaking { -toward } else { way.normalized() }, |out| bring_to_bear(cell, out, toward));
    let aim = cell.pos + gaze * FORAGE_GAZE;
    PlayerInput {
        move_x: way.x,
        move_z: way.y,
        aim_x: aim.x,
        aim_z: aim.y,
        jet: panicking && closing && can_dash(cell),
        toxin_bomb: parting.is_some(),
        ..PlayerInput::default()
    }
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
    fn seconds(whim: i32) -> f32 {
        between(BOUT_SECONDS, (whim as f32 * GOLDEN).fract())
    }

    fn read(cell: &PlayerCell, time: f32) -> Self {
        let (seconds, whim) = (Self::seconds(cell.whim), cell.whim as f32);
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

    fn volleying(&self) -> bool {
        (0.0..VOLLEY_BEAT).contains(&self.phase)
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

fn screen<'a>(cell: &PlayerCell, goal: Vec2, ctx: &AiContext<'a>) -> Option<&'a Obstacle> {
    ctx.obstacles.iter().find(|o| o.solid() && (o.y - cell.y).abs() < LAYER_REACH && segment_hits_disc(cell.pos, goal, o.pos, o.radius))
}

fn way_round(cell: &PlayerCell, rock: &Obstacle, toward: Vec2) -> f32 {
    (cell.pos - rock.pos).dot(toward.perp()).signum()
}

fn detour(cell: &PlayerCell, goal: Vec2, ctx: &AiContext<'_>) -> Vec2 {
    let toward = (goal - cell.pos).normalized();
    screen(cell, goal, ctx).map_or(Vec2::ZERO, |rock| toward.perp() * (way_round(cell, rock, toward) * DETOUR_LEAN))
}

fn shun(cell: &PlayerCell, ctx: &AiContext<'_>) -> Vec2 {
    let berth = cell.radius() + WALL_BERTH;
    walls(cell.pos, cell.y, ctx).fold(Vec2::ZERO, |sum, wall| sum + wall.out * (1.0 - wall.room / berth).max(0.0)) * WALL_PUSH
}

fn can_dash(cell: &PlayerCell) -> bool {
    cell.dash_cooldown <= 0.0 && cell.energy > WINDED
}

fn bring_to_bear(cell: &PlayerCell, out: Vec2, toward: Vec2) -> Vec2 {
    let astray = wrap_angle(toward.angle() - out.angle());
    rotate(Vec2::from_angle(cell.heading), astray - astray.clamp(-SPRAY_CONE, SPRAY_CONE))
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

fn duel(cell: &PlayerCell, enemy: &EnemySnapshot, ctx: &AiContext<'_>) -> PlayerInput {
    let to_enemy = enemy.pos - cell.pos;
    let (gap, toward) = (to_enemy.len(), to_enemy.normalized());
    let side = toward.perp();
    let bout = Bout::read(cell, ctx.time);
    let room = |at: Vec2| nearest_wall(at, cell.y, ctx).room - cell.radius();
    let screen = screen(cell, enemy.pos, ctx);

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
    let can_dash = can_dash(cell);
    let winded = cell.energy < WINDED;

    let trained = cell.mounts(OrganKind::Needler).any(|out| wrap_angle(out.angle() - toward.angle()).abs() < GUN_CONE);
    let gland = cell.mounts(OrganKind::Toxin).next();
    let coils = cell.free_coils();
    let bladeless = !cell.organs.iter().any(|o| o.kind.is_blade());
    let skirmishing = bladeless && (trained || gland.is_some() || coils > 0.0);

    let slipping = threatened && reflex < SLIP_ODDS;
    let yielding = enemy.charge > LEADING_CHARGE && reflex < SLIP_ODDS;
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
    let dash = can_dash && (slipping || pinned || feinting || vaulting);
    let committed = cell.charge > COMMIT_CHARGE && !dash;

    let eager = opening || (0.0..OPENING_BEAT).contains(&bout.phase) && (lined_up || bout.gambit != Gambit::Stalk);
    let winding = if cell.charge > 0.0 { cell.charge < enough || barred } else { eager && in_range && !winded && !resetting && (opening || !yielding) };
    let shock = !bladeless && (winding || dash && cell.charge > 0.0);
    let striking = cell.lunge > 0.0 || cell.charge > 0.0 && !shock;
    let idle = !dash && !shock && !striking;

    let volleying = bout.volleying();
    let surfing = idle && trained && stared_at && lunged_at && !winded && cell.dart_cooldown <= 0.0;
    let shooting = volleying && idle && trained && clear && !barred && cell.energy > WINDED + DART_ENERGY && (GUN_GAP.0..GUN_GAP.1).contains(&gap);
    let spraying = volleying && gland.is_some() && clear && gap < SPRAY_GAP && cell.energy > if resetting || !enemy.armor_angles.is_empty() { WINDED } else { SPRAY_RESERVE };
    let span = gap - enemy.radius;
    let zap = volleying && coils > 0.0 && clear && !barred && match storm_fuel(cell, ctx.bombs) {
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
        way_round(cell, rock, toward)
    } else if knockable && !lined_up && chance(strafe_seed + 1.0) < 0.6 {
        -off_line.signum()
    } else {
        (chance(strafe_seed) - 0.5).signum()
    };
    let strafe = side * if room(cell.pos + side * (turn * DASH_ROOM)) < 0.0 { -turn } else { turn };
    let closing = ((gap - ring) / RING_SLACK).clamp(-1.0, 1.0);
    let escape = |lean: f32| {
        let ways = [lean, -lean].map(|turn| rotate(-toward, turn));
        ways.into_iter().max_by(|a, b| room(cell.pos + *a * DASH_ROOM).total_cmp(&room(cell.pos + *b * DASH_ROOM))).unwrap()
    };
    let way = if committed {
        Vec2::ZERO
    } else if dash {
        escape(if vaulting && !slipping { VAULT_LEAN } else { core::f32::consts::FRAC_PI_2 })
    } else if striking {
        toward
    } else if surfing {
        escape(SURF_LEAN)
    } else {
        (toward * closing + strafe * (1.0 - 0.4 * closing.abs()) + shun(cell, ctx) + compute_bomb_dodge(cell, ctx.bombs)).clamp_len(1.0)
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
        bring_to_bear(cell, out, toward) * gap
    } else {
        rotate(to_enemy + enemy.vel * DUEL_LEAD, clumsy)
    };
    let aim = cell.pos + gaze;
    let stride = if dash { way } else { way * BOT_COMBAT_PACE };
    PlayerInput {
        move_x: stride.x,
        move_z: stride.y,
        aim_x: aim.x,
        aim_z: aim.y,
        jet: dash,
        shock,
        parry: false,
        chirp: surfing || shooting,
        toxin_bomb: spraying,
        inhale: zap,
        ..PlayerInput::default()
    }
}

pub fn choose_next_upgrade(cell: &PlayerCell) -> Option<(OrganKind, f32)> {
    let (kind, at) = wishlist(cell, BUILDS[cell.build].plan)[0];
    (planned_level(cell, kind, at) < BOT_MAX_LEVEL && cell.dna >= cell.price(kind, at)).then_some((kind, at))
}

fn planned_level(cell: &PlayerCell, kind: OrganKind, at: f32) -> u8 {
    let mounted = cell.organs.iter().filter(|o| o.kind == kind && wrap_angle(o.angle_offset - at).abs() < 0.12);
    mounted.map(|o| o.level).max().unwrap_or(0)
}

pub fn wishlist(cell: &PlayerCell, plan: &[(OrganKind, f32)]) -> Vec<(OrganKind, f32)> {
    let mut wishes = plan.to_vec();
    wishes.sort_by_key(|&(kind, at)| planned_level(cell, kind, at));
    wishes
}

pub(crate) fn weigh_pursuit(cell: &mut PlayerCell, ctx: &AiContext<'_>, elapsed: f32) {
    let provoked = cell.last_attacker_peer == cell.forsaken && cell.aggro_timer > FRESH_GRUDGE;
    cell.truce = if provoked { 0.0 } else { (cell.truce - elapsed).max(0.0) };
    let prey = nearest_enemy(cell, ctx).filter(|_| cell.boss.is_none());
    let Some(prey) = prey else {
        (cell.quarry, cell.chase) = (0, 0.0);
        return;
    };
    if prey.peer_id != cell.quarry {
        (cell.quarry, cell.chase) = (prey.peer_id, 0.0);
    }
    let gap = prey.pos - cell.pos;
    let chasing = cell.vel.dot(gap.normalized()) > FLIGHT_SPEED;
    let toll = match (gap.len() > AT_GRIPS, prey.vel.dot(gap.normalized()) > FLIGHT_SPEED) {
        (true, _) if screen(cell, prey.pos, ctx).is_some() => SCREENED_TOLL,
        (true, _) if chasing => 1.0,
        (true, _) => 0.0,
        (false, true) => TAILING_TOLL,
        (false, false) => -1.0,
    };
    cell.chase = (cell.chase + toll * elapsed).max(0.0);
    if cell.chase > CHASE_SECONDS {
        (cell.forsaken, cell.truce) = (prey.peer_id, TRUCE_SECONDS);
        (cell.quarry, cell.chase) = (0, 0.0);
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

pub fn steer(heading: f32, spin: f32, goal: f32) -> f32 {
    (wrap_angle(goal - heading) * 1.7 - spin * 0.06).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::ObstacleKind;
    use crate::world::WorldSim;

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

    fn volleys() -> f32 {
        let me = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
        let volleying = (0..4000).filter(|&i| (0.0..VOLLEY_BEAT).contains(&Bout::read(&me, i as f32 * 0.183).phase));
        volleying.count() as f32 / 4000.0
    }

    fn share(inputs: &[PlayerInput], wanted: impl Fn(&PlayerInput) -> bool) -> f32 {
        inputs.iter().filter(|i| wanted(i)).count() as f32 / inputs.len() as f32
    }

    #[test]
    fn a_duelist_circles_both_ways_with_its_nose_on_the_rival() {
        let inputs = bouts(6.0, |_, _| {});
        assert!(inputs.iter().all(|i| i.free_move && i.aim_x > 5.0 && i.aim_z.abs() < 2.0 && Vec2::new(i.move_x, i.move_z).len() < BOT_COMBAT_PACE + 1e-3));
        let (left, right) = (share(&inputs, |i| i.move_z > 0.5), share(&inputs, |i| i.move_z < -0.5));
        assert!(left > 0.3 && right > 0.3, "left {left} right {right}");
    }

    #[test]
    fn a_duelist_aims_where_its_rival_is_and_never_ahead_of_a_dash() {
        let aims = |drift: f32| bouts(6.0, |_, rival| rival.vel = Vec2::new(0.0, drift)).iter().map(|i| (i.aim_x, i.aim_z)).collect::<Vec<_>>();
        assert!(aims(25.0) == aims(0.0) && aims(-25.0) == aims(0.0));
    }

    #[test]
    fn organs_rest_for_most_of_a_bout() {
        assert!((0.15..0.25).contains(&volleys()), "firing {} of the time", volleys());
    }

    #[test]
    fn a_duelist_leaves_breathing_room_between_attacks() {
        let inputs = bouts(6.0, |_, _| {});
        let attacks = inputs.windows(2).filter(|pair| pair[1].shock && !pair[0].shock).count();
        let pause = inputs.len() as f32 * 0.183 / attacks as f32;
        assert!((BOUT_SECONDS.0..6.5).contains(&pause), "attacks every {pause} s");
    }

    #[test]
    fn a_duelist_slips_only_a_few_of_the_telegraphed_lunges() {
        let inputs = bouts(5.0, |_, rival| (rival.lunge, rival.vel) = (0.3, Vec2::new(-25.0, 0.0)));
        let slipped = share(&inputs, |i| i.jet);
        assert!((0.03..0.07).contains(&slipped), "slipped {slipped}");
        assert!(inputs.iter().filter(|i| i.jet).all(|i| i.move_x.abs() < 1e-3 && i.move_z.abs() > 0.99), "a slip must go sideways");
        assert_eq!(share(&bouts(5.0, |_, _| {}), |i| i.jet), 0.0, "nothing to answer");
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
        assert!(coiled(0.35).iter().filter(|i| !i.jet).all(|i| Vec2::new(i.aim_x, i.aim_z).normalized() == nose && (i.move_x, i.move_z) == (0.0, 0.0)));
        assert!(coiled(COMMIT_CHARGE).iter().all(|i| Vec2::new(i.aim_x, i.aim_z).normalized().dot(nose) < 0.9), "a green charge still tracks");
    }

    #[test]
    fn neighbouring_whims_never_share_a_rhythm() {
        for whim in 0..1000 {
            let (own, next) = (Bout::seconds(whim), Bout::seconds(whim + 1));
            assert!((BOUT_SECONDS.0..BOUT_SECONDS.1).contains(&own) && (own - next).abs() > 0.2, "{whim}: {own} against {next}");
        }
    }

    #[test]
    fn a_duelist_flinches_at_a_ripe_charge_but_not_at_a_green_or_distant_one() {
        let flinched = |gap: f32, charge: f32| share(&bouts(gap, |_, rival| rival.charge = charge), |i| i.jet);
        assert!((0.03..0.07).contains(&flinched(7.0, 0.7)), "flinched {}", flinched(7.0, 0.7));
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
        assert!((0.05..0.11).contains(&vaulted), "vaulted {vaulted}");
    }

    #[test]
    fn a_duelist_punishes_a_stun_within_reach_and_never_dives_on_a_distant_one() {
        let stunned = |gap: f32| bouts(gap, |_, rival| rival.stun = 0.3);
        assert_eq!(share(&stunned(6.0), |i| i.shock && i.move_x > 0.0), 1.0);
        assert_eq!(share(&stunned(11.0), |i| i.jet || i.shock), 0.0);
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
        let turned_away = bouts(6.0, |me, rival| (me.charge, rival.heading, _) = (LUNGE_CHARGE.1, 0.0, parrying(rival)));
        assert!(share(&turned_away, |i| !i.shock) > 0.7, "a parry facing elsewhere guards nothing");
    }

    #[test]
    fn a_duelist_shoots_only_from_afar_and_never_through_cover_or_a_parry() {
        const AFAR: f32 = GUN_GAP.1 - 0.1;
        let shots = |gap: f32, stage: fn(&mut PlayerCell, &mut PlayerCell)| {
            share(&bouts(gap, |me, rival| (graft(me, &[(OrganKind::Needler, 0.48)]), stage(me, rival)).0), |i| i.chirp)
        };
        assert_eq!(shots(AFAR, |_, _| {}), volleys());
        assert_eq!([shots(4.0, |_, _| {}), shots(15.0, |_, _| {})], [0.0; 2]);
        assert_eq!(shots(AFAR, |_, rival| rival.parry = 0.2), 0.0);
        assert_eq!(shots(AFAR, |me, _| me.energy = WINDED), 0.0);
        assert_eq!(share(&bouts(9.0, |_, _| {}), |i| i.chirp || i.toxin_bomb || i.inhale), 0.0, "a bare duelist has nothing to fire");
        let (mut me, rival) = (PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic), PlayerCell::new(1, false, 1, Vec2::new(9.0, 0.0), DepthLayer::Pelagic));
        graft(&mut me, &[(OrganKind::Needler, 0.48)]);
        let rock = Obstacle::new(ObstacleKind::Grain, Vec2::new(4.5, 0.0), 0.0, 1.5, 0.5);
        assert_eq!(share(&bouts_amid(&me, &rival, &[], &[rock]), |i| i.chirp), 0.0);
    }

    #[test]
    fn a_duelist_surfs_its_recoil_out_of_a_lunge() {
        let inputs = bouts(5.0, |me, rival| (graft(me, &[(OrganKind::Needler, 0.48)]), (rival.lunge, rival.vel) = (0.3, Vec2::new(-25.0, 0.0))).0);
        assert!(inputs.iter().all(|i| !(i.chirp && i.jet)));
        let surfed: Vec<_> = inputs.iter().filter(|i| i.chirp).collect();
        assert!(surfed.len() > inputs.len() / 10, "surfed {} of {}", surfed.len(), inputs.len());
        for i in surfed {
            let (shot, way) = (Vec2::new(i.aim_x, i.aim_z).normalized(), Vec2::new(i.move_x, i.move_z).normalized());
            assert!(shot.dot(way) < -0.99 && way.x < -0.6 && way.y.abs() > 0.6, "recoil must carry it back and off the line");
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
        assert_eq!([sprayed(5.0, 100.0, false), sprayed(5.0, 40.0, true)], [volleys(); 2]);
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
        assert_eq!([zapped(4.5, 0, 1.0), zapped(5.0, STORM_MIN_PUFFS, 1.0)], [volleys(); 2]);
        assert_eq!([zapped(10.0, 0, 1.0), zapped(10.0, STORM_MIN_PUFFS, 1.0), zapped(5.0, STORM_MIN_PUFFS, 0.3)], [0.0; 3]);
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
            let guard = bouts_amid(&sim.players[0], &rival, &[], &[]).into_iter().find(|i| !i.jet && !i.shock).unwrap();
            sim.set_player_input(1, PlayerInput { aim_x: guard.aim_x, aim_z: guard.aim_z, free_move: true, ..PlayerInput::default() });
            sim.step(1.0 / 60.0);
        }
        assert!(off_line(&sim) < 0.2 && before > 0.6, "the plate stayed {:.2} rad off, from {before:.2}", off_line(&sim));
    }

    #[test]
    fn a_duelist_that_lost_its_blade_fights_with_what_is_left() {
        let spare = |organs: &'static [(OrganKind, f32)]| move |me: &mut PlayerCell, _: &mut PlayerCell| (graft(me, organs), disarm(me)).0;
        let gunner = bouts(6.0, spare(&[(OrganKind::Needler, 0.48)]));
        assert_eq!((share(&gunner, |i| i.shock), share(&gunner, |i| i.move_x < 0.0), share(&gunner, |i| i.chirp)), (0.0, 1.0, volleys()), "a gunner keeps its distance and fires");
        let sprayer = bouts(6.0, spare(&[(OrganKind::Toxin, 1.7), (OrganKind::Shock, -0.95)]));
        assert!(sprayer.iter().all(|i| i.toxin_bomb == i.inhale && !i.shock && i.move_x > 0.0), "a sprayer closes in");
        assert_eq!(share(&sprayer, |i| i.toxin_bomb), volleys());
        assert_eq!(share(&bouts(6.0, |me, rival| (disarm(me), rival.stun = 0.3).0), |i| i.shock), 0.0, "without a blade there is nothing to lunge with");
        let cornered = bouts_amid(
            &{ let mut me = PlayerCell::new(-100, true, 2, Vec2::new(12.0, 0.0), DepthLayer::Pelagic); spare(&[(OrganKind::Needler, 0.48)])(&mut me, &mut PlayerCell::new(1, false, 1, Vec2::ZERO, DepthLayer::Pelagic)); me },
            &PlayerCell::new(1, false, 1, Vec2::new(18.0, 0.0), DepthLayer::Pelagic),
            &[],
            &[],
        );
        assert_eq!(share(&cornered, |i| i.shock), 0.0, "not even a rival against the wall is worth an empty lunge");
    }

    struct Pond {
        rivals: Vec<PlayerCell>,
        pickups: Vec<Pickup>,
        primitives: Vec<Primitive>,
        obstacles: Vec<Obstacle>,
    }

    impl Pond {
        fn empty() -> Self {
            Self { rivals: Vec::new(), pickups: Vec::new(), primitives: Vec::new(), obstacles: Vec::new() }
        }

        fn rival(mut self, peer_id: i32, x: f32) -> Self {
            let mut rival = PlayerCell::new(peer_id, false, 1, Vec2::new(x, 0.0), DepthLayer::Pelagic);
            rival.infancy = 0.0;
            self.rivals.push(rival);
            self
        }

        fn pickup(mut self, kind: PickupKind, x: f32, z: f32) -> Self {
            let organ_kind = OrganKind::Flagellum;
            self.pickups.push(Pickup { active: true, kind, organ_kind, pos: Vec2::new(x, z), y: 0.0, vel: Vec2::ZERO, value: FEAST_VALUE - 1.0, ttl: 45.0, captor: 0, digest: 0.0 });
            self
        }

        fn feast(self, x: f32, z: f32) -> Self {
            let mut pond = self.pickup(PickupKind::Biomass, x, z);
            pond.pickups.last_mut().unwrap().value = 9.0;
            pond
        }

        fn obstacle(mut self, kind: ObstacleKind, x: f32, z: f32) -> Self {
            self.obstacles.push(Obstacle::new(kind, Vec2::new(x, z), DepthLayer::Pelagic.y_height(), 5.0, 0.5));
            self
        }

        fn primitive(mut self, species: PrimitiveSpecies, x: f32, z: f32) -> Self {
            self.primitives.push(Primitive::spawn(species, Vec2::new(x, z), DepthLayer::Pelagic, 0.5));
            self
        }

        fn inputs_of(&self, me: &PlayerCell) -> Vec<PlayerInput> {
            let enemies: Vec<_> = self.rivals.iter().map(EnemySnapshot::from_cell).collect();
            let moment = |i: i32| AiContext {
                time: i as f32 * 0.183,
                mode: GameMode::Ffa,
                phase: MatchPhase::PlanktonRush,
                arena_radius: 56.0,
                enemies: &enemies,
                pickups: &self.pickups,
                primitives: &self.primitives,
                bombs: &[],
                darts: &[],
                obstacles: &self.obstacles,
            };
            (0..4000).map(|i| decide_input(me, &moment(i))).map(|(input, helm)| (input, assert!(helm.is_none())).0).collect()
        }

        fn inputs(&self) -> Vec<PlayerInput> {
            self.inputs_of(&forager(0.0))
        }
    }

    fn forager(wound: f32) -> PlayerCell {
        let mut me = PlayerCell::new(-100, true, 2, Vec2::ZERO, DepthLayer::Pelagic);
        me.body.wounds[0] = wound;
        me
    }

    fn heads(inputs: &[PlayerInput], x: f32, z: f32) -> bool {
        let goal = Vec2::new(x, z).normalized();
        inputs.iter().all(|i| {
            let (way, gaze) = (Vec2::new(i.move_x, i.move_z), Vec2::new(i.aim_x, i.aim_z));
            i.free_move && !i.jet && !i.shock && way.len() < 0.8 && way.normalized().dot(goal) > 0.999 && gaze.normalized().dot(goal) > 0.999
        })
    }

    #[test]
    fn a_bot_never_parries() {
        let lunging = |rival: &mut PlayerCell| (rival.lunge, rival.vel, rival.heading) = (0.3, Vec2::new(-25.0, 0.0), core::f32::consts::PI);
        let mut pond = Pond::empty().rival(1, 5.0);
        lunging(&mut pond.rivals[0]);
        let inputs = [bouts(5.0, |_, rival| lunging(rival)), bouts(7.0, |_, rival| rival.charge = 0.7), pond.inputs()].concat();
        assert!(inputs.iter().all(|i| i.free_move && !i.parry));
    }

    #[test]
    fn a_pond_bot_fights_the_nearest_rival_in_sight_like_a_duelist() {
        let inputs = Pond::empty().rival(1, 9.0).rival(2, -6.0).inputs();
        assert!(inputs.iter().all(|i| i.aim_x < -5.0));
        assert!(share(&inputs, |i| i.shock) > 0.1);
    }

    #[test]
    fn a_pond_bot_grazes_until_a_rival_comes_within_sight() {
        let grazing = |x: f32| Pond::empty().rival(1, x).pickup(PickupKind::Flesh, 0.0, 9.0).inputs();
        assert!(heads(&grazing(SIGHT + 0.1), 0.0, 1.0));
        assert!(grazing(SIGHT - 0.1).iter().all(|i| i.aim_x > 9.0));
    }

    #[test]
    fn grass_hides_an_ambusher_but_only_sometimes_shakes_off_a_hunter() {
        let mut pond = Pond::empty().rival(1, 9.0).pickup(PickupKind::Flesh, 0.0, 9.0);
        pond.rivals[0].hidden = true;
        let hunting = |me: &PlayerCell| share(&pond.inputs_of(me), |i| i.aim_x > 8.0);
        assert!(heads(&pond.inputs(), 0.0, 1.0), "an ambusher nobody tracked stays unseen");
        assert_eq!(hunting(&PlayerCell { hidden: true, ..forager(0.0) }), 1.0, "cells in the grass see each other");
        for tracker in [PlayerCell { quarry: 1, ..forager(0.0) }, PlayerCell { last_attacker_peer: 1, aggro_timer: 5.0, ..forager(0.0) }] {
            let pursued = hunting(&tracker);
            assert!((pursued - (1.0 - JUKE_ODDS)).abs() < 0.1, "pursued {pursued}");
        }
    }

    #[test]
    fn a_pond_bot_leaves_newborns_and_forsaken_prey_alone() {
        let mut pond = Pond::empty().rival(1, 6.0).pickup(PickupKind::Biomass, 0.0, 9.0);
        let mut me = forager(0.0);
        (me.forsaken, me.truce) = (1, 1.0);
        assert!(heads(&pond.inputs_of(&me), 0.0, 1.0));
        pond.rivals[0].infancy = 5.0;
        assert!(heads(&pond.inputs(), 0.0, 1.0));
        (me.truce, me.last_attacker_peer, me.aggro_timer) = (0.0, 1, 5.0);
        assert!(!heads(&pond.inputs_of(&me), 0.0, 1.0), "a newborn that bites is fair game");
    }

    #[test]
    fn a_forager_eats_the_nearest_safe_morsel_and_never_scrap_organs_or_stingers() {
        let bait = || Pond::empty().pickup(PickupKind::TornOrgan, 2.0, 0.0).primitive(PrimitiveSpecies::Parasite, 3.0, 0.0).primitive(PrimitiveSpecies::PlayerClone, 0.0, 3.0);
        assert!(heads(&bait().pickup(PickupKind::Flesh, -9.0, 0.0).primitive(PrimitiveSpecies::Photocyte, 0.0, -10.0).inputs(), -1.0, 0.0));
        assert!(heads(&bait().pickup(PickupKind::Biomass, -11.0, 0.0).primitive(PrimitiveSpecies::Flagellate, 0.0, -10.0).inputs(), 0.0, -1.0));
        let drifting = bait().inputs();
        assert!(share(&drifting, |i| i.move_x < 0.0) > 0.4 && share(&drifting, |i| i.move_x > 0.0) > 0.4, "with nothing to eat it patrols");
    }

    #[test]
    fn only_a_wounded_bot_wants_a_remedy_and_a_deep_wound_outranks_a_fight() {
        let calm = Pond::empty().pickup(PickupKind::Heal, 0.0, 12.0).pickup(PickupKind::Flesh, 5.0, 0.0);
        assert!(heads(&calm.inputs(), 1.0, 0.0) && heads(&calm.inputs_of(&forager(0.1)), 0.0, 1.0));
        let fight = |z: f32| Pond::empty().rival(1, 6.0).pickup(PickupKind::Heal, 0.0, z);
        assert!(heads(&fight(REMEDY_REACH - 0.1).inputs_of(&forager(DEEP_WOUND + 0.01)), 0.0, 1.0));
        for (reach, wound) in [(REMEDY_REACH + 0.1, DEEP_WOUND + 0.01), (REMEDY_REACH - 0.1, DEEP_WOUND - 0.01)] {
            assert!(fight(reach).inputs_of(&forager(wound)).iter().all(|i| i.aim_x > 5.0), "{wound} deep, remedy {reach} away");
        }
    }

    #[test]
    fn a_critically_wounded_pond_bot_dashes_for_the_grass_away_from_its_pursuer() {
        let mut pond = Pond::empty().rival(1, 6.0).obstacle(ObstacleKind::Mat, 9.0, 3.0).obstacle(ObstacleKind::Mat, -9.0, 12.0);
        let grass = Vec2::new(-9.0, 12.0).normalized();
        let flown = |pond: &Pond, wound: f32| {
            let inputs = pond.inputs_of(&forager(wound));
            inputs.iter().all(|i| !i.shock && Vec2::new(i.move_x, i.move_z).dot(grass) > FLEE_PACE - 1e-3).then(|| share(&inputs, |i| i.jet))
        };
        assert_eq!(flown(&pond, 0.52), Some(0.0), "a rival that stands still is not worth a dash");
        pond.rivals[0].vel = Vec2::new(-10.0, 0.0);
        assert_eq!((flown(&pond, 0.52), flown(&pond, FLEE_WOUND - 0.01)), (Some(1.0), None));

        let mut me = PlayerCell { hidden: true, ..forager(0.52) };
        pond.obstacles[1].pos = Vec2::ZERO;
        assert!(pond.inputs_of(&me).iter().all(|i| (i.move_x, i.move_z) == (-SLINK_PACE, 0.0) && !i.jet && !i.shock && !i.toxin_bomb), "unseen it slinks away");
        me.pos = Vec2::new(-4.0, 0.0);
        assert!(pond.inputs_of(&me).iter().all(|i| (i.move_x, i.move_z) == (0.0, 0.0)), "it never slinks out of its cover");
    }

    #[test]
    fn a_pond_bot_converges_on_a_distant_feast_past_nearer_plankton() {
        let pond = |x: f32| Pond::empty().primitive(PrimitiveSpecies::Photocyte, 0.0, 5.0).feast(x, 0.0);
        assert!(heads(&pond(30.0).inputs(), 1.0, 0.0));
        assert!(heads(&pond(FEAST_REACH + 0.1).inputs(), 0.0, 1.0));
        let heap = (0..FEAST_COURSES).fold(pond(-6.0), |pond, _| pond.feast(30.0, 0.0));
        assert!(heads(&heap.inputs(), 1.0, 0.0), "a heap outranks a lone pellet nearby");
    }

    #[test]
    fn a_forager_swims_around_the_rock_in_its_way() {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        sim.banish_wilds();
        sim.obstacles = vec![Obstacle::new(ObstacleKind::Grain, Vec2::new(6.0, 0.0), 0.0, 3.0, 0.5)];
        sim.add_player(-100, true, 1);
        let snack = Vec2::new(12.0, 0.0);
        sim.spawn_pickup(PickupKind::Biomass, OrganKind::Flagellum, snack, 0.0, Vec2::ZERO, 12.0);
        let eaten = (0..600).any(|_| {
            sim.step(1.0 / 60.0);
            sim.pickups.iter().all(|k| k.captor == -100)
        });
        assert!(eaten, "stuck at {:?}", sim.players[0].pos);
    }

    #[test]
    fn a_gunner_that_keeps_its_distance_does_not_call_a_truce() {
        let rival = EnemySnapshot::from_cell(&PlayerCell { infancy: 0.0, ..PlayerCell::new(1, false, 1, Vec2::new(9.0, 0.0), DepthLayer::Pelagic) });
        let ctx = AiContext {
            time: 0.0,
            mode: GameMode::Ffa,
            phase: MatchPhase::PlanktonRush,
            arena_radius: 56.0,
            enemies: &[rival],
            pickups: &[],
            primitives: &[],
            bombs: &[],
            darts: &[],
            obstacles: &[],
        };
        let forsakes = |speed: f32| {
            let mut me = forager(0.0);
            me.vel = Vec2::new(speed, 0.0);
            (0..100).any(|_| (weigh_pursuit(&mut me, &ctx, 0.1), me.forsaken == 1).1)
        };
        assert!(forsakes(7.0) && !forsakes(0.0));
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

    #[test]
    fn a_rich_bot_stops_growing_once_every_planned_organ_hits_level_one() {
        for (index, build) in BUILDS.iter().enumerate() {
            let mut sim = WorldSim::new(42, GameMode::Ffa);
            sim.add_player(-100, true, 1);
            sim.adopt_build(-100, index, 1);
            let bot = &mut sim.players[0];
            bot.dna = 1e6;
            bot.genome.sale = OrganKind::ALL.into_iter().find(|kind| build.plan.iter().all(|(planned, _)| planned != kind));
            let purchases = (0..100).map_while(|_| choose_next_upgrade(bot).map(|(kind, at)| bot.attach_or_upgrade_organ(kind, at))).count();
            assert_eq!(purchases, build.plan.len() * BOT_MAX_LEVEL as usize - 2, "{}", build.name);
            assert_eq!(bot.organs.len(), build.plan.len(), "{} bought outside its plan", build.name);
            assert!(bot.organs.iter().all(|o| o.level == BOT_MAX_LEVEL), "{} grew {:?}", build.name, bot.organs);
        }
    }

    #[test]
    fn a_rich_bot_never_clones_itself() {
        let mut me = forager(0.0);
        me.dna = 1e6;
        assert!(Pond::empty().rival(1, 6.0).inputs_of(&me).iter().all(|i| !i.mitosis));
    }
}
