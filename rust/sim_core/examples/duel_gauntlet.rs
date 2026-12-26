mod lab;
use lab::stats::Estimate;
use lab::{parallel, Dice, DT};
use serde::Serialize;
use sim_core::body::segment_hits_disc;
use sim_core::*;
use std::collections::VecDeque;
use std::fmt;
use std::time::Instant;

const USAGE: &str = "duel_gauntlet [--rounds n] [--json [file]] [--real-water]
duel_gauntlet --replay <A> <B> <seed> [--real-water]";
const ROUNDS: usize = 4;
const ROUND_CAP: f32 = 45.0;
const PEERS: [i32; 2] = [1, 2];
const FLUID_MARGIN: f32 = 4.0;

const REACTION_TICKS: [f32; 2] = [9.0, 14.0];
const JAB_REACH: f32 = 6.5;
const POKE_REACH: f32 = 5.5;
const CHARGED_REACH: f32 = 8.5;
const LUNGE_REACH: f32 = 11.0;
const RIPE_CHARGE: f32 = 0.6;
const STARING: f32 = 0.6;
const TELEGRAPH: f32 = 0.15;
const COMMITTED: f32 = 0.9;
const QUICK_JAB: f32 = 0.15;
const PUNISH_CHARGE: f32 = 0.4;
const LAST_MOMENT: f32 = 0.1;
const PARRY_NERVE: f32 = 0.45;
const FEINT_ODDS: f32 = 0.15;
const FEINT_ODDS_AGAINST_PARRIER: f32 = 0.6;
const WINDED: f32 = 28.0;
const RING_SLACK: f32 = 1.5;
const WALL_BERTH: f32 = 1.2;
const ELBOW_ROOM: f32 = 4.0;

const CLINCH: f32 = 3.2;
const JAB_CHARGE: f32 = 0.25;
const DASH_WINDOW: f32 = 0.25;
const DODGE_WINDOW: f32 = 0.35;
const FOLLOW_THROUGH: f32 = 0.12;
const CLASH_ECHO: f32 = 0.25;
const SPAM: [Archetype; 2] = [Archetype::Rusher, Archetype::SpamClicker];
const PODIUM: usize = 3;
const CHAIN_GAP: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
enum Archetype {
    Rusher,
    SpamClicker,
    SniperCharger,
    FeintBaiter,
    CounterTurtle,
    Sidewinder,
    WallSlammer,
    WhiffPunisher,
    HyperAggro,
    Kiter,
    MixedDuelist,
}

impl Archetype {
    const ALL: [Self; 11] = [
        Self::Rusher, Self::SpamClicker, Self::SniperCharger, Self::FeintBaiter, Self::CounterTurtle,
        Self::Sidewinder, Self::WallSlammer, Self::WhiffPunisher, Self::HyperAggro, Self::Kiter,
        Self::MixedDuelist,
    ];

    fn named(name: &str) -> Self {
        Self::ALL.into_iter().find(|a| format!("{a:?}").eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("no archetype {name}, pick one of {:?}", Self::ALL))
    }

    const fn strafe_seconds(self) -> [f32; 2] {
        match self {
            Self::Sidewinder => [0.35, 0.8],
            _ => [1.0, 2.2],
        }
    }
}

#[derive(Clone, Copy)]
struct Glimpse {
    pos: Vec2,
    vel: Vec2,
    nose: Vec2,
    charge: f32,
    lunging: bool,
    parrying: bool,
    stun: f32,
    recovery: f32,
}

impl Glimpse {
    fn of(p: &PlayerCell) -> Self {
        Self {
            pos: p.pos,
            vel: p.vel,
            nose: Vec2::from_angle(p.heading),
            charge: p.charge,
            lunging: p.lunge > 0.0,
            parrying: p.parry > 0.0,
            stun: p.stun,
            recovery: p.recovery,
        }
    }

    fn window(&self) -> f32 {
        self.stun.max(self.recovery)
    }
}

struct Wall {
    out: Vec2,
    room: f32,
}

struct Scene<'a> {
    sim: &'a WorldSim,
    me: &'a PlayerCell,
    foe: Glimpse,
    gap: f32,
    toward: Vec2,
    side: Vec2,
}

impl Scene<'_> {
    fn walls(&self, at: Vec2) -> impl Iterator<Item = Wall> + '_ {
        let rim = Wall { out: -at.normalized(), room: self.sim.arena_radius - at.len() };
        let rocks = self.sim.obstacles.iter().map(move |o| Wall { out: (at - o.pos).normalized(), room: (at - o.pos).len() - o.radius });
        rocks.chain([rim])
    }

    fn nearest_wall(&self, at: Vec2) -> Wall {
        self.walls(at).min_by(|a, b| a.room.total_cmp(&b.room)).unwrap()
    }

    fn screen(&self) -> Option<&Obstacle> {
        self.sim.obstacles.iter().find(|o| segment_hits_disc(self.me.pos, self.foe.pos, o.pos, o.radius))
    }

    fn avoidance(&self) -> Vec2 {
        let berth = self.me.radius() + WALL_BERTH;
        let shun = self.walls(self.me.pos).fold(Vec2::ZERO, |sum, wall| sum + wall.out * (1.6 * (1.0 - wall.room / berth).max(0.0)));
        let around = self.screen().map_or(Vec2::ZERO, |rock| self.side * (self.me.pos - rock.pos).dot(self.side).signum());
        shun + around
    }

    fn orbit(&self, ring: f32, turn: f32) -> Vec2 {
        let closing = ((self.gap - ring) / RING_SLACK).clamp(-1.0, 1.0);
        self.toward * closing + self.side * (turn * (1.0 - 0.4 * closing.abs()))
    }

    fn sidestep(&self) -> Vec2 {
        let room = |way: Vec2| self.nearest_wall(self.me.pos + way * ELBOW_ROOM).room;
        if room(self.side) > room(-self.side) { self.side } else { -self.side }
    }

    fn lead(&self, seconds: f32) -> Vec2 {
        self.foe.pos + self.foe.vel * seconds
    }

    fn wind(&self, enough: f32, wanted: bool) -> bool {
        let me = self.me;
        let ready = me.lunge <= 0.0 && me.lunge_cooldown <= 0.0 && me.dash_timer <= 0.0 && me.stun <= 0.0 && me.energy > WINDED;
        if me.charge > 0.0 { me.charge < enough } else { wanted && ready && self.screen().is_none() }
    }

    fn can_dash(&self) -> bool {
        self.me.dash_cooldown <= 0.0 && self.me.energy > WINDED && self.me.stun <= 0.0
    }

    fn can_parry(&self) -> bool {
        self.me.parry_cooldown <= 0.0 && self.me.charge == 0.0 && self.me.lunge <= 0.0 && self.me.energy > WINDED
    }

    fn threatened(&self) -> bool {
        self.gap < LUNGE_REACH && self.foe.nose.dot(-self.toward) > STARING && (self.foe.lunging || self.foe.charge > RIPE_CHARGE)
    }

    fn incoming(&self) -> bool {
        self.threatened() && (self.foe.lunging || self.foe.charge > COMMITTED)
    }

    fn interruptible(&self) -> bool {
        !self.foe.lunging && (TELEGRAPH..RIPE_CHARGE).contains(&self.foe.charge)
    }

    fn cornered(&self) -> bool {
        self.nearest_wall(self.me.pos).room < self.me.radius() + 2.0
    }

    fn punish_charge(&self) -> f32 {
        if self.foe.window() > LAST_MOMENT {
            1.0
        } else if self.gap < JAB_REACH {
            QUICK_JAB
        } else {
            PUNISH_CHARGE
        }
    }
}

struct Order {
    way: Vec2,
    aim: Vec2,
    hold: bool,
    dash: bool,
    parry: bool,
}

struct Pilot {
    style: Archetype,
    dice: Dice,
    reaction: usize,
    seen: VecDeque<Glimpse>,
    rhythm: f32,
    turn: f32,
    turns_at: f32,
    struck_at: f32,
    bait: f32,
    flanking: bool,
    nerve: f32,
    feinting: bool,
    foe_parries: bool,
}

impl Pilot {
    fn new(style: Archetype, seed: u64) -> Self {
        let mut dice = Dice(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ style as u64);
        dice.unit();
        let (reaction, rhythm) = (dice.between(REACTION_TICKS) as usize, dice.unit());
        Self { style, dice, reaction, seen: VecDeque::new(), rhythm, turn: 1.0, turns_at: 0.0, struck_at: 0.0, bait: 0.45, flanking: false, nerve: 0.0, feinting: false, foe_parries: false }
    }

    fn perceive(&mut self, foe: &PlayerCell) -> Glimpse {
        self.seen.push_front(Glimpse::of(foe));
        self.seen.truncate(self.reaction + 1);
        let mut glimpse = *self.seen.back().unwrap();
        let age = (self.seen.len() - 1) as f32 * DT;
        glimpse.pos += glimpse.vel * age;
        (glimpse.stun, glimpse.recovery) = (glimpse.stun - age, glimpse.recovery - age);
        glimpse
    }

    fn clicks(&self, now: f32, period: f32) -> bool {
        (now / period + self.rhythm).fract() < 0.5
    }

    fn drive(&mut self, sim: &WorldSim, seat: usize) -> PlayerInput {
        let (me, now) = (&sim.players[seat], sim.time);
        let foe = self.perceive(&sim.players[1 - seat]);
        let to_foe = foe.pos - me.pos;
        let toward = to_foe.normalized();
        let scene = Scene { sim, me, foe, gap: to_foe.len(), toward, side: toward.perp() };
        self.foe_parries |= foe.parrying;
        if me.lunge > 0.0 {
            (self.struck_at, self.flanking) = (now, false);
        }
        if now >= self.turns_at {
            self.turn = if self.dice.unit() < 0.7 { -self.turn } else { self.turn };
            self.turns_at = now + self.dice.between(self.style.strafe_seconds());
        }
        let open = foe.window() > 0.0;
        let order = self.decide(&scene, now, open);
        let way = if order.dash { order.way.normalized() } else { (order.way + scene.avoidance()).clamp_len(1.0) };
        PlayerInput {
            move_x: way.x,
            move_z: way.y,
            aim_x: order.aim.x,
            aim_z: order.aim.y,
            jet: order.dash,
            shock: order.hold,
            parry: order.parry,
            free_move: true,
            ..PlayerInput::default()
        }
    }

    fn decide(&mut self, s: &Scene<'_>, now: f32, open: bool) -> Order {
        let idle = now - self.struck_at;
        let stroll = |ring: f32| Order { way: s.orbit(ring, self.turn), aim: s.lead(0.08), hold: false, dash: false, parry: false };
        match self.style {
            Archetype::Rusher => Order { way: s.toward, aim: s.foe.pos, hold: s.gap < 7.0 && self.clicks(now, 0.22), ..stroll(0.0) },
            Archetype::SpamClicker => Order { hold: s.gap < JAB_REACH && self.clicks(now, 0.12), ..stroll(3.6) },
            Archetype::SniperCharger => {
                let lined_up = Vec2::from_angle(s.me.heading).dot(s.toward) > 0.94 && s.gap < LUNGE_REACH && s.screen().is_none();
                let enough = if s.gap < JAB_REACH { 0.6 } else { 1.0 };
                let waiting = s.me.charge >= 1.0 && !lined_up;
                Order { aim: s.lead(0.2), hold: waiting || s.wind(enough, s.gap < LUNGE_REACH + 1.0), ..stroll(7.5) }
            }
            Archetype::FeintBaiter => self.bait_and_flank(s, open, stroll(6.8)),
            Archetype::CounterTurtle => {
                let riposte = s.me.riposte > 0.0 || s.foe.stun > 0.0;
                let parry = s.incoming() && s.can_parry();
                let hold = !parry && s.wind(if riposte { 0.35 } else { 0.55 }, s.gap < CHARGED_REACH && (riposte || idle > 3.0));
                Order { way: s.orbit(5.5, self.turn * 0.6), hold, parry, ..stroll(5.5) }
            }
            Archetype::Sidewinder => {
                let opening = open || s.interruptible();
                let dodge = s.threatened();
                let pounce = opening && s.gap > POKE_REACH && s.screen().is_none();
                let dash = s.can_dash() && (dodge || pounce);
                let flanked = s.foe.nose.dot(-s.toward) < STARING;
                let hold = !dash && s.wind(QUICK_JAB, s.gap < POKE_REACH && (opening || flanked || idle > 1.5));
                let easy = stroll(if opening { 3.6 } else { 4.8 });
                let way = if !dash { easy.way } else if dodge { s.sidestep() } else { s.toward + s.side * (self.turn * 0.8) };
                Order { way, hold, dash, ..easy }
            }
            Archetype::WallSlammer => {
                let wall = s.nearest_wall(s.foe.pos);
                let anvil = -wall.out;
                let lined_up = s.toward.dot(anvil) > 0.85 && wall.room < 6.0;
                let around = -s.side.dot(anvil).signum();
                let hold = s.wind(1.0, s.gap < LUNGE_REACH && (lined_up || idle > 3.0));
                Order { way: s.orbit(6.2, around), hold, ..stroll(6.2) }
            }
            Archetype::WhiffPunisher => {
                let dash = s.can_dash() && s.threatened() && s.me.charge == 0.0;
                let hold = !dash && s.wind(if open { s.punish_charge() } else { PUNISH_CHARGE }, s.gap < LUNGE_REACH && (open || idle > 4.0));
                let easy = stroll(if open { 5.0 } else { 9.5 });
                Order { way: if dash { s.sidestep() - s.toward * 0.7 } else { easy.way }, hold, dash, ..easy }
            }
            Archetype::HyperAggro => {
                let dash = s.can_dash() && (JAB_REACH..13.0).contains(&s.gap) && s.screen().is_none();
                let parry = s.threatened() && s.gap < 4.5 && s.can_parry();
                let hold = !dash && !parry && s.wind(0.12, s.gap < JAB_REACH && idle > 0.3);
                let easy = stroll(3.0);
                Order { way: if dash { s.toward } else { easy.way }, hold, dash, parry, ..easy }
            }
            Archetype::Kiter => {
                let rushed = s.foe.vel.dot(-s.toward) > 2.0;
                let dash = s.can_dash() && s.gap < 4.5 && s.me.charge == 0.0;
                let cornered = s.cornered();
                let slide = if cornered || dash { s.sidestep() } else { Vec2::ZERO };
                let retreat = if s.gap < 10.0 { -s.toward } else { s.toward };
                let hold = !dash && s.wind(0.7, s.gap < CHARGED_REACH && (rushed || open || cornered));
                Order { way: retreat + slide * 1.4, hold, dash, ..stroll(9.0) }
            }
            Archetype::MixedDuelist => self.mix_it_up(s, open, idle, stroll(if open || s.interruptible() { 4.0 } else { 5.0 })),
        }
    }

    fn mix_it_up(&mut self, s: &Scene<'_>, open: bool, idle: f32, easy: Order) -> Order {
        if !s.threatened() {
            self.nerve = self.dice.unit();
        } else if self.nerve < PARRY_NERVE && s.can_parry() {
            return Order { parry: s.incoming(), ..easy };
        } else if s.can_dash() {
            return Order { way: s.sidestep(), dash: true, ..easy };
        }
        if s.cornered() && s.can_dash() && s.gap < CHARGED_REACH && !open && s.me.charge == 0.0 {
            return Order { way: s.sidestep(), dash: true, ..easy };
        }
        if s.me.lunge > 0.0 {
            let odds = if self.foe_parries { FEINT_ODDS_AGAINST_PARRIER } else { FEINT_ODDS };
            self.feinting = self.dice.unit() < odds;
        }
        let interrupting = s.interruptible() && s.gap < POKE_REACH;
        if self.flanking || self.feinting && !open && !interrupting && idle > 0.9 {
            return self.bait_and_flank(s, open, easy);
        }
        let enough = if open { s.punish_charge() } else if interrupting { QUICK_JAB } else { RIPE_CHARGE };
        let hold = s.wind(enough, s.gap < CHARGED_REACH && (open || interrupting || idle > 0.9));
        Order { hold, ..easy }
    }

    fn bait_and_flank(&mut self, s: &Scene<'_>, open: bool, easy: Order) -> Order {
        if self.flanking {
            let hold = s.wind(if open { s.punish_charge() } else { 0.3 }, s.gap < CHARGED_REACH);
            return Order { way: s.toward + s.side * (self.turn * 0.5), hold, ..easy };
        }
        if s.me.charge == 0.0 {
            self.bait = self.dice.between([0.35, 0.55]);
        }
        let ripe = s.me.charge >= self.bait;
        if ripe && !open && s.can_dash() {
            self.flanking = true;
            return Order { way: s.sidestep() + s.toward * 0.35, hold: true, dash: true, ..easy };
        }
        let hold = s.wind(if open { s.punish_charge() } else { self.bait }, s.gap < CHARGED_REACH + 1.0 && (open || s.can_dash()));
        Order { hold, ..easy }
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Outcome {
    Live,
    Whiffed,
    Clashed,
    Parried,
    Hit,
}

#[derive(Clone, Copy)]
enum Beat {
    Charge,
    Dash { feint: bool, moved: Option<f32> },
    Strike { charge: f32, outcome: Outcome },
    Whiff { dodged: bool },
    Hit { damage: f32, facing: f32, lunging: bool },
    Guard { caught: bool },
    Riposte,
    Clash,
    Slam { damage: f32 },
    Death,
}

struct Moment {
    time: f32,
    actor: usize,
    beat: Beat,
    hp: [f32; 2],
}

impl Moment {
    fn concludes_before(&self, next: &Self) -> bool {
        let given_up = matches!(self.beat, Beat::Whiff { .. }) && self.actor == next.actor;
        next.beat.opens() && (self.beat.closes() || given_up)
    }
}

impl Beat {
    fn opens(&self) -> bool {
        matches!(self, Self::Charge | Self::Dash { .. } | Self::Strike { .. } | Self::Guard { .. })
    }

    fn closes(&self) -> bool {
        matches!(self, Self::Hit { .. } | Self::Clash | Self::Slam { .. })
    }
}

impl fmt::Display for Beat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Charge => write!(f, "CHARGE"),
            Self::Dash { feint, moved } => {
                write!(f, "{}DASH", if feint { "FEINT " } else { "" })?;
                moved.map_or(Ok(()), |moved| write!(f, " ({moved:.1}u)"))
            }
            Self::Strike { charge, .. } if charge < JAB_CHARGE => write!(f, "JAB"),
            Self::Strike { charge, .. } => write!(f, "LUNGE {:.0}%", charge * 100.0),
            Self::Whiff { dodged } => write!(f, "{}", if dodged { "WHIFF (dodged)" } else { "WHIFF" }),
            Self::Hit { damage, facing, lunging } => {
                let place = match facing {
                    _ if !lunging => "SCRAPE",
                    ..-0.5 => "BACK HIT",
                    ..0.5 => "FLANK HIT",
                    _ => "HIT",
                };
                write!(f, "{place} (-{damage:.0} HP)")
            }
            Self::Guard { caught } => write!(f, "{}", if caught { "PARRY" } else { "EMPTY PARRY" }),
            Self::Riposte => write!(f, "CLANG"),
            Self::Clash => write!(f, "BLADE CLASH"),
            Self::Slam { damage } => write!(f, "SLAMMED INTO WALL (-{damage:.0} HP)"),
            Self::Death => write!(f, "DIES"),
        }
    }
}

#[derive(Clone, Copy)]
struct Stance {
    charge: f32,
    guarding: bool,
    pos: Vec2,
}

impl Stance {
    fn of(p: &PlayerCell) -> Self {
        Self { charge: p.charge, guarding: p.was_parrying, pos: p.pos }
    }
}

struct Swing {
    moment: usize,
    ended_at: Option<f32>,
}

struct Leap {
    moment: usize,
    from: Vec2,
    started_at: f32,
}

#[derive(Default)]
struct Watch {
    swing: Option<Swing>,
    leap: Option<Leap>,
    dashed_at: Option<f32>,
    guard: Option<usize>,
}

#[derive(Default)]
struct Referee {
    moments: Vec<Moment>,
    watches: [Watch; 2],
    clashed_at: Option<f32>,
}

impl Referee {
    fn note(&mut self, sim: &WorldSim, actor: usize, beat: Beat) -> usize {
        self.moments.push(Moment { time: sim.time, actor, beat, hp: [0, 1].map(|i| sim.players[i].hp.max(0.0)) });
        self.moments.len() - 1
    }

    fn resolve(&mut self, attacker: usize, result: Outcome) -> bool {
        let Some(swing) = &self.watches[attacker].swing else { return false };
        let Beat::Strike { outcome, .. } = &mut self.moments[swing.moment].beat else { unreachable!() };
        *outcome = if result > *outcome { result } else { *outcome };
        true
    }

    fn observe(&mut self, sim: &WorldSim, before: [Stance; 2]) {
        for (i, was) in before.into_iter().enumerate() {
            self.follow_stance(sim, i, was);
        }
        for event in &sim.events {
            self.read_event(sim, event, &before);
        }
        (0..2).for_each(|i| self.settle(sim, i));
    }

    fn follow_stance(&mut self, sim: &WorldSim, i: usize, was: Stance) {
        let now = Stance::of(&sim.players[i]);
        if was.charge < JAB_CHARGE && now.charge >= JAB_CHARGE {
            self.note(sim, i, Beat::Charge);
        }
        if now.guarding && !was.guarding {
            self.watches[i].guard = Some(self.note(sim, i, Beat::Guard { caught: false }));
        }
    }

    fn launch(&mut self, sim: &WorldSim, i: usize, was: Stance) {
        if sim.players[i].input.jet {
            let moment = self.note(sim, i, Beat::Dash { feint: was.charge >= JAB_CHARGE, moved: None });
            self.watches[i].leap = Some(Leap { moment, from: was.pos, started_at: sim.time });
            self.watches[i].dashed_at = Some(sim.time);
        } else {
            self.finish_swing(sim, i, sim.time);
            let moment = self.note(sim, i, Beat::Strike { charge: was.charge, outcome: Outcome::Live });
            self.watches[i].swing = Some(Swing { moment, ended_at: None });
        }
    }

    fn read_event(&mut self, sim: &WorldSim, event: &SimEvent, before: &[Stance; 2]) {
        let at = Vec2::new(event.x, event.z);
        let seat_of = |peer: f32| PEERS.iter().position(|&p| p as f32 == peer).unwrap();
        let nearest = || if (sim.players[0].pos - at).len() < (sim.players[1].pos - at).len() { 0 } else { 1 };
        match event.kind {
            EVENT_DASH => {
                let seat = seat_of(event.param_b);
                self.launch(sim, seat, before[seat]);
            }
            EVENT_PIERCE => {
                let out = Vec2::from_angle(event.param_b);
                let inward = |i: usize| (sim.players[i].pos - at).dot(-out);
                let victim = if inward(0) > inward(1) { 0 } else { 1 };
                let attacker = 1 - victim;
                let toward = (sim.players[attacker].pos - sim.players[victim].pos).normalized();
                let lunging = self.resolve(attacker, Outcome::Hit);
                self.note(sim, attacker, Beat::Hit { damage: event.param_a, facing: Vec2::from_angle(sim.players[victim].heading).dot(toward), lunging });
            }
            EVENT_PARRY => {
                let defender = seat_of(event.param_b);
                let guard = self.watches[defender].guard.take().unwrap();
                self.moments[guard].beat = Beat::Guard { caught: true };
                self.resolve(1 - defender, Outcome::Parried);
                self.note(sim, defender, Beat::Riposte);
            }
            EVENT_BLOCK_CLANG if event.param_b == 1.0 => {
                let struck = [0, 1].map(|i| self.resolve(i, Outcome::Clashed));
                if self.clashed_at.is_none_or(|last| sim.time - last > CLASH_ECHO) {
                    self.note(sim, if struck[0] { 0 } else { 1 }, Beat::Clash);
                }
                self.clashed_at = Some(sim.time);
            }
            EVENT_CRUSH => {
                self.note(sim, nearest(), Beat::Slam { damage: event.param_a });
            }
            EVENT_CELL_DEATH => {
                self.note(sim, seat_of(event.param_a), Beat::Death);
            }
            _ => {}
        }
    }

    fn settle(&mut self, sim: &WorldSim, i: usize) {
        let p = &sim.players[i];
        if let Some(leap) = self.watches[i].leap.take_if(|leap| sim.time - leap.started_at >= DASH_WINDOW) {
            let Beat::Dash { moved, .. } = &mut self.moments[leap.moment].beat else { unreachable!() };
            *moved = Some((p.pos - leap.from).len());
        }
        let Some(swing) = &mut self.watches[i].swing else { return };
        if p.lunge <= 0.0 {
            let ended_at = *swing.ended_at.get_or_insert(sim.time);
            if sim.time - ended_at >= FOLLOW_THROUGH {
                self.finish_swing(sim, i, ended_at);
            }
        }
    }

    fn finish_swing(&mut self, sim: &WorldSim, i: usize, ended_at: f32) {
        let Some(swing) = self.watches[i].swing.take() else { return };
        let Beat::Strike { outcome, .. } = &mut self.moments[swing.moment].beat else { unreachable!() };
        if *outcome == Outcome::Live {
            *outcome = Outcome::Whiffed;
            let dodged = self.watches[1 - i].dashed_at.is_some_and(|dash| (ended_at - dash).abs() <= DODGE_WINDOW);
            let whiff = self.note(sim, i, Beat::Whiff { dodged });
            self.moments[whiff].time = ended_at;
        }
    }
}

#[derive(Default)]
struct Spacing {
    ticks: f32,
    sum: f32,
    squares: f32,
    clinched: f32,
}

impl Spacing {
    fn add(&mut self, gap: f32) {
        self.ticks += 1.0;
        self.sum += gap;
        self.squares += gap * gap;
        self.clinched += if gap < CLINCH { 1.0 } else { 0.0 };
    }

    fn mean(&self) -> f32 {
        self.sum / self.ticks
    }

    fn variance(&self) -> f32 {
        (self.squares / self.ticks - self.mean() * self.mean()).max(0.0)
    }
}

struct Fight {
    seats: [Archetype; 2],
    seconds: f32,
    alive: [bool; 2],
    spacing: Spacing,
    moments: Vec<Moment>,
}

impl Fight {
    fn timed_out(&self) -> bool {
        self.alive == [true, true]
    }

    fn score(&self, seat: usize) -> f32 {
        0.5 + 0.5 * (self.alive[seat] as u8 as f32 - self.alive[1 - seat] as u8 as f32)
    }
}

fn fight(seats: [Archetype; 2], seed: u64, real_water: bool) -> Fight {
    let mut sim = WorldSim::new(seed, GameMode::Duel);
    PEERS.iter().zip(0..).for_each(|(&peer, team)| sim.add_player(peer, false, team));
    let rim = sim.arena_radius + FLUID_MARGIN;
    sim.fluid.narrow(-rim, rim);
    sim.fluid.calm_water = !real_water;
    let mut pilots = seats.map(|style| Pilot::new(style, seed));
    let (mut referee, mut spacing) = (Referee::default(), Spacing::default());
    while sim.time < ROUND_CAP && sim.players.iter().all(|p| p.alive) {
        let inputs = [0, 1].map(|seat| pilots[seat].drive(&sim, seat));
        PEERS.into_iter().zip(inputs).for_each(|(peer, input)| sim.set_player_input(peer, input));
        let before = [0, 1].map(|i| Stance::of(&sim.players[i]));
        sim.step(DT);
        referee.observe(&sim, before);
        sim.events.clear();
        spacing.add((sim.players[0].pos - sim.players[1].pos).len());
    }
    Fight { seats, seconds: sim.time, alive: [0, 1].map(|i| sim.players[i].alive), spacing, moments: referee.moments }
}

#[derive(Serialize)]
struct Standing {
    archetype: Archetype,
    win_rate: Estimate,
    wins: usize,
    losses: usize,
    draws: usize,
    against: Vec<Option<f32>>,
    jabs_per_10s: f32,
    charged_lunges_per_10s: f32,
    lunge_hit_rate: f32,
    dashes_per_10s: f32,
    feints_per_10s: f32,
    parries_per_10s: f32,
}

#[derive(Serialize)]
struct Clinch {
    clinch_pct: f32,
    mean_spacing: f32,
    spacing_std: f32,
    scrape_damage_pct: f32,
}

#[derive(Serialize)]
struct Clarity {
    dashes_per_10s: f32,
    avg_dash_displacement_u: f32,
    jabs_per_10s: f32,
    charged_lunges_per_10s: f32,
    feints_per_10s: f32,
    lunge_hit_rate: f32,
    lunge_whiff_rate: f32,
    lunge_stopped_rate: f32,
    jab_hit_rate: f32,
    charged_hit_rate: f32,
    dash_dodges_per_fight: f32,
    parry_attempts_per_10s: f32,
    parry_clangs_per_fight: f32,
    blade_clashes_per_fight: f32,
    wall_slams_per_fight: f32,
    avg_round_sec: f32,
    timeout_pct: f32,
}

#[derive(Serialize)]
struct Diversity {
    win_spread: f32,
    shannon_eff_archetypes: f32,
}

#[derive(Serialize)]
struct Report {
    fights: usize,
    rounds_per_pair: usize,
    real_water: bool,
    wall_seconds: f32,
    spam_in_top_3: Vec<Archetype>,
    standings: Vec<Standing>,
    clinch: Clinch,
    clarity: Clarity,
    diversity: Diversity,
}

fn tally(fights: &[&Fight], seat_of: impl Fn(&Fight) -> Option<usize>, wanted: impl Fn(&Beat) -> bool) -> f32 {
    let of = |fight: &Fight| fight.moments.iter().filter(|m| seat_of(fight).is_none_or(|seat| seat == m.actor) && wanted(&m.beat)).count();
    fights.iter().map(|fight| of(fight)).sum::<usize>() as f32
}

fn share(part: f32, whole: f32) -> f32 {
    if whole > 0.0 { part / whole } else { 0.0 }
}

fn jab(beat: &Beat) -> bool {
    matches!(beat, Beat::Strike { charge, .. } if *charge < JAB_CHARGE)
}

fn charged(beat: &Beat) -> bool {
    matches!(beat, Beat::Strike { charge, .. } if *charge >= JAB_CHARGE)
}

fn settled(beat: &Beat) -> bool {
    matches!(beat, Beat::Strike { outcome, .. } if *outcome != Outcome::Live)
}

fn ended(beat: &Beat, wanted: Outcome) -> bool {
    matches!(beat, Beat::Strike { outcome, .. } if *outcome == wanted)
}

fn dash(beat: &Beat) -> bool {
    matches!(beat, Beat::Dash { .. })
}

fn feint(beat: &Beat) -> bool {
    matches!(beat, Beat::Dash { feint: true, .. })
}

fn guard(beat: &Beat) -> bool {
    matches!(beat, Beat::Guard { .. })
}

impl Standing {
    fn of(archetype: Archetype, all: &[Fight]) -> Self {
        let seat_of = |fight: &Fight| fight.seats.iter().position(|&s| s == archetype);
        let own: Vec<&Fight> = all.iter().filter(|fight| seat_of(fight).is_some()).collect();
        let scores: Vec<(Archetype, f32)> = own.iter().map(|fight| seat_of(fight).unwrap()).zip(&own).map(|(seat, fight)| (fight.seats[1 - seat], fight.score(seat))).collect();
        let against = |rival: Archetype| {
            let met: Vec<f32> = scores.iter().filter(|(who, _)| *who == rival).map(|(_, score)| *score).collect();
            (!met.is_empty()).then(|| met.iter().sum::<f32>() / met.len() as f32)
        };
        let ended_with = |score: f32| scores.iter().filter(|(_, s)| *s == score).count();
        let tens = own.iter().map(|fight| fight.seconds).sum::<f32>() / 10.0;
        let count = |wanted: &dyn Fn(&Beat) -> bool| tally(&own, seat_of, wanted);
        Self {
            archetype,
            win_rate: Estimate::wilson(scores.iter().map(|(_, score)| score).sum(), scores.len() as f32),
            wins: ended_with(1.0),
            losses: ended_with(0.0),
            draws: ended_with(0.5),
            against: Archetype::ALL.map(against).to_vec(),
            jabs_per_10s: count(&jab) / tens,
            charged_lunges_per_10s: count(&charged) / tens,
            lunge_hit_rate: share(count(&|b| ended(b, Outcome::Hit)), count(&settled)),
            dashes_per_10s: count(&dash) / tens,
            feints_per_10s: count(&feint) / tens,
            parries_per_10s: count(&guard) / tens,
        }
    }
}

impl Report {
    fn of(all: &[Fight], rounds_per_pair: usize, real_water: bool, wall_seconds: f32) -> Self {
        let mut standings: Vec<Standing> = Archetype::ALL.map(|archetype| Standing::of(archetype, all)).into();
        standings.sort_by(|a, b| b.win_rate.value.total_cmp(&a.win_rate.value));
        let points: f32 = standings.iter().map(|s| s.win_rate.value).sum();
        let entropy: f32 = standings.iter().map(|s| s.win_rate.value / points).filter(|p| *p > 0.0).map(|p| -p * p.ln()).sum();

        let fights = all.len() as f32;
        let seconds: f32 = all.iter().map(|fight| fight.seconds).sum();
        let tens = seconds / 10.0;
        let everyone: Vec<&Fight> = all.iter().collect();
        let count = |wanted: &dyn Fn(&Beat) -> bool| tally(&everyone, |_| None, wanted);
        let strikes = count(&settled);
        let landed = |wanted: fn(&Beat) -> bool| share(count(&|b| wanted(b) && ended(b, Outcome::Hit)), count(&|b| wanted(b) && settled(b)));
        let beats = || all.iter().flat_map(|fight| &fight.moments).map(|m| m.beat);
        let leaps: Vec<f32> = beats().filter_map(|beat| if let Beat::Dash { moved, .. } = beat { moved } else { None }).collect();
        let wounds: Vec<(f32, bool)> = beats().filter_map(|beat| if let Beat::Hit { damage, lunging, .. } = beat { Some((damage, lunging)) } else { None }).collect();
        let scraped: f32 = wounds.iter().filter(|(_, lunging)| !lunging).map(|(damage, _)| damage).sum();
        let over_time = |of: fn(&Spacing) -> f32| all.iter().map(|fight| of(&fight.spacing) * fight.spacing.ticks).sum::<f32>() / all.iter().map(|fight| fight.spacing.ticks).sum::<f32>();

        Self {
            fights: all.len(),
            rounds_per_pair,
            real_water,
            wall_seconds,
            spam_in_top_3: standings.iter().take(PODIUM).map(|s| s.archetype).filter(|a| SPAM.contains(a)).collect(),
            clinch: Clinch {
                clinch_pct: over_time(|s| s.clinched / s.ticks) * 100.0,
                mean_spacing: over_time(Spacing::mean),
                spacing_std: over_time(Spacing::variance).sqrt(),
                scrape_damage_pct: share(scraped, wounds.iter().map(|(damage, _)| damage).sum()) * 100.0,
            },
            clarity: Clarity {
                dashes_per_10s: count(&dash) / tens,
                avg_dash_displacement_u: share(leaps.iter().sum(), leaps.len() as f32),
                jabs_per_10s: count(&jab) / tens,
                charged_lunges_per_10s: count(&charged) / tens,
                feints_per_10s: count(&feint) / tens,
                lunge_hit_rate: share(count(&|b| ended(b, Outcome::Hit)), strikes),
                lunge_whiff_rate: share(count(&|b| ended(b, Outcome::Whiffed)), strikes),
                lunge_stopped_rate: share(count(&|b| ended(b, Outcome::Parried) || ended(b, Outcome::Clashed)), strikes),
                jab_hit_rate: landed(jab),
                charged_hit_rate: landed(charged),
                dash_dodges_per_fight: count(&|b| matches!(b, Beat::Whiff { dodged: true })) / fights,
                parry_attempts_per_10s: count(&guard) / tens,
                parry_clangs_per_fight: count(&|b| matches!(b, Beat::Guard { caught: true })) / fights,
                blade_clashes_per_fight: count(&|b| matches!(b, Beat::Clash)) / fights,
                wall_slams_per_fight: count(&|b| matches!(b, Beat::Slam { .. })) / fights,
                avg_round_sec: seconds / fights,
                timeout_pct: all.iter().filter(|fight| fight.timed_out()).count() as f32 / fights * 100.0,
            },
            diversity: Diversity { win_spread: standings[0].win_rate.value - standings[standings.len() - 1].win_rate.value, shannon_eff_archetypes: entropy.exp() },
            standings,
        }
    }

    fn print(&self) {
        println!("=== DUEL GAUNTLET: {} fights, {} rounds per pair, {} water, {:.2} s", self.fights, self.rounds_per_pair, if self.real_water { "real" } else { "calm" }, self.wall_seconds);
        println!("\n    {:<14} {:>18}  {:>8}  per 10 s: {:>5} {:>6} {:>5} {:>6} {:>6} {:>5}  win% against {}", "archetype", "win rate [95% CI]", "W-L-D", "jab", "lunge", "dash", "feint", "parry", "hit%", Archetype::ALL.map(|a| format!("{:>4}", &format!("{a:?}")[..4])).join(" "));
        for (place, s) in self.standings.iter().enumerate() {
            let against: Vec<String> = s.against.iter().map(|score| score.map_or(format!("{:>4}", "-"), |score| format!("{:>4.0}", score * 100.0))).collect();
            let flag = if self.spam_in_top_3.contains(&s.archetype) { "  <-- SPAM IN TOP 3" } else { "" };
            println!(
                "{:>2}. {:<14} {:>18}  {:>8}            {:>5.1} {:>6.1} {:>5.1} {:>6.1} {:>6.1} {:>4.0}%               {}{flag}",
                place + 1, format!("{:?}", s.archetype), s.win_rate.percent(), format!("{}-{}-{}", s.wins, s.losses, s.draws),
                s.jabs_per_10s, s.charged_lunges_per_10s, s.dashes_per_10s, s.feints_per_10s, s.parries_per_10s, s.lunge_hit_rate * 100.0, against.join(" "),
            );
        }
        let (k, c, d) = (&self.clinch, &self.clarity, &self.diversity);
        println!("\nSPAM CHECK  {}", if self.spam_in_top_3.is_empty() { "ok, neither Rusher nor SpamClicker is in the top 3".to_string() } else { format!("FAIL, top 3 holds {:?}", self.spam_in_top_3) });
        println!("\nANTI-MOSHPIT");
        println!("  clinch_pct {:.1}% (centers < {CLINCH} u)   mean_spacing {:.2} u   spacing_std {:.2} u (inside a round)   scrape_damage_pct {:.1}% (wounds outside any lunge)", k.clinch_pct, k.mean_spacing, k.spacing_std, k.scrape_damage_pct);
        println!("\nMOVES (both duelists together)       per 10 s   per fight");
        let per_fight = |per_10s: f32| per_10s * c.avg_round_sec / 10.0;
        for (name, rate) in [("dashes", c.dashes_per_10s), ("jabs", c.jabs_per_10s), ("charged_lunges", c.charged_lunges_per_10s), ("feints", c.feints_per_10s), ("parry_attempts", c.parry_attempts_per_10s)] {
            println!("  {name:<34} {rate:>8.2}   {:>9.2}", per_fight(rate));
        }
        for (name, count) in [("dash_dodges", c.dash_dodges_per_fight), ("parry_clangs", c.parry_clangs_per_fight), ("blade_clashes", c.blade_clashes_per_fight), ("wall_slams", c.wall_slams_per_fight)] {
            println!("  {name:<34} {:>8.2}   {count:>9.2}", count * 10.0 / c.avg_round_sec);
        }
        println!("\nCLARITY");
        println!("  avg_dash_displacement {:.2} u in {DASH_WINDOW} s", c.avg_dash_displacement_u);
        println!("  lunge_hit_rate {:.0}%   lunge_whiff_rate {:.0}%   parried or clashed {:.0}%   (jabs land {:.0}%, charged {:.0}%)", c.lunge_hit_rate * 100.0, c.lunge_whiff_rate * 100.0, c.lunge_stopped_rate * 100.0, c.jab_hit_rate * 100.0, c.charged_hit_rate * 100.0);
        println!("  avg_round_sec {:.1}   timeout_pct {:.1}% ({ROUND_CAP:.0} s cap)", c.avg_round_sec, c.timeout_pct);
        println!("\nDIVERSITY\n  win_spread {:.0} points   shannon_eff_archetypes {:.2} of {}", d.win_spread * 100.0, d.shannon_eff_archetypes, Archetype::ALL.len());
    }
}

fn gauntlet(rounds: usize, real_water: bool) -> Report {
    let pairs: Vec<[Archetype; 2]> = Archetype::ALL.iter().enumerate().flat_map(|(i, &a)| Archetype::ALL[i + 1..].iter().map(move |&b| [a, b])).collect();
    let clock = Instant::now();
    let fights = parallel(pairs.len() * rounds, |job| {
        let ([a, b], round) = (pairs[job / rounds], job % rounds);
        fight(if round % 2 == 0 { [a, b] } else { [b, a] }, (round / 2 + 1) as u64, real_water)
    });
    Report::of(&fights, rounds, real_water, clock.elapsed().as_secs_f32())
}

fn replay(seats: [Archetype; 2], seed: u64, real_water: bool) {
    let mut bout = fight(seats, seed, real_water);
    bout.moments.sort_by(|a, b| a.time.total_cmp(&b.time));
    let [a, b] = seats.map(|s| format!("{s:?}"));
    println!("=== {a} vs {b}, seed {seed} (HP on the right: {a} | {b})");
    for chain in bout.moments.chunk_by(|a, b| b.time - a.time < CHAIN_GAP && !a.concludes_before(b)) {
        let mut speaker = None;
        let words: Vec<String> = chain
            .iter()
            .map(|m| {
                let name = if speaker.replace(m.actor) == Some(m.actor) { String::new() } else { format!("{:?} ", seats[m.actor]) };
                format!("{name}{}", m.beat)
            })
            .collect();
        let [left, right] = chain[chain.len() - 1].hp;
        println!("[{:5.2}s] {}   [{left:.0} | {right:.0}]", chain[0].time, words.join(" -> "));
    }
    let verdict = match bout.alive {
        [true, false] => format!("{a} wins"),
        [false, true] => format!("{b} wins"),
        [false, false] => "both die".to_string(),
        [true, true] => "time runs out".to_string(),
    };
    println!("=== {verdict} at {:.2} s, clinched {:.0}% of the time, mean spacing {:.1} u", bout.seconds, bout.spacing.clinched / bout.spacing.ticks * 100.0, bout.spacing.mean());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).map(|at| &args[at + 1..]);
    let real_water = after("--real-water").is_some();
    if let Some(rest) = after("--replay") {
        let [a, b, seed, ..] = rest else { panic!("{USAGE}") };
        return replay([Archetype::named(a), Archetype::named(b)], seed.parse().expect(USAGE), real_water);
    }
    let rounds = after("--rounds").map_or(ROUNDS, |rest| rest.first().expect(USAGE).parse().expect(USAGE));
    assert!(rounds > 0 && rounds % 2 == 0, "every seed is played from both seats, so --rounds must be even");
    let report = gauntlet(rounds, real_water);
    let Some(rest) = after("--json") else { return report.print() };
    let json = serde_json::to_string_pretty(&report).unwrap();
    match rest.first().filter(|file| !file.starts_with("--")) {
        Some(file) => std::fs::write(file, json).unwrap(),
        None => println!("{json}"),
    }
}
