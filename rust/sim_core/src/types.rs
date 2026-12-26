#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn len_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn normalized(self) -> Self {
        let l = self.len();
        if l > 1e-5 {
            Self::new(self.x / l, self.y / l)
        } else {
            Self::ZERO
        }
    }

    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }

    #[inline]
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }

    #[inline]
    pub fn from_angle(a: f32) -> Self {
        Self::new(a.cos(), a.sin())
    }

    #[inline]
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    #[inline]
    pub fn clamp_len(self, max_len: f32) -> Self {
        let lsq = self.len_sq();
        if lsq > max_len * max_len {
            let inv = max_len / lsq.sqrt();
            Self::new(self.x * inv, self.y * inv)
        } else {
            self
        }
    }
}

impl core::ops::Add for Vec2 {
    type Output = Self;
    #[inline]
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y)
    }
}

impl core::ops::AddAssign for Vec2 {
    #[inline]
    fn add_assign(&mut self, r: Self) {
        self.x += r.x;
        self.y += r.y;
    }
}

impl core::ops::Sub for Vec2 {
    type Output = Self;
    #[inline]
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y)
    }
}

impl core::ops::Mul<f32> for Vec2 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}

impl core::ops::Neg for Vec2 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DepthLayer {
    Surface = 0,
    Pelagic = 1,
    Abyss = 2,
}

impl DepthLayer {
    pub const ALL: [Self; 3] = [Self::Surface, Self::Pelagic, Self::Abyss];

    #[inline]
    pub const fn y_height(self) -> f32 {
        match self {
            Self::Surface => 9.5,
            Self::Pelagic => 0.0,
            Self::Abyss => -9.5,
        }
    }

    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Surface,
            1 => Self::Pelagic,
            _ => Self::Abyss,
        }
    }

    #[inline]
    pub const fn shallower(self) -> Self {
        match self {
            Self::Surface => Self::Surface,
            Self::Pelagic => Self::Surface,
            Self::Abyss => Self::Pelagic,
        }
    }

    #[inline]
    pub const fn deeper(self) -> Self {
        match self {
            Self::Surface => Self::Pelagic,
            Self::Pelagic => Self::Abyss,
            Self::Abyss => Self::Abyss,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum OrganKind {
    Spike = 0,
    Mandible = 1,
    Flagellum = 2,
    Jet = 3,
    Toxin = 4,
    Shock = 5,
    Armor = 6,
    Sucker = 7,
    Limb = 8,
    Ocellus = 9,
    Needler = 10,
    Reflexor = 11,
    Vacuole = 12,
    Plastid = 13,
}

impl OrganKind {
    pub const ALL: [Self; 14] = [
        Self::Spike, Self::Mandible, Self::Flagellum, Self::Jet, Self::Toxin, Self::Shock, Self::Armor, Self::Sucker,
        Self::Limb, Self::Ocellus, Self::Needler, Self::Reflexor, Self::Vacuole, Self::Plastid,
    ];
    pub const COUNT: usize = Self::ALL.len();

    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        Self::ALL[v as usize]
    }

    #[inline]
    pub const fn is_weapon(self) -> bool {
        matches!(self, Self::Spike | Self::Mandible | Self::Toxin | Self::Shock | Self::Sucker | Self::Needler | Self::Vacuole)
    }

    #[inline]
    pub const fn glut(self) -> f32 {
        match self {
            Self::Armor | Self::Needler | Self::Toxin | Self::Shock | Self::Vacuole | Self::Sucker | Self::Limb => 0.25,
            Self::Flagellum => 0.03,
            _ => 0.10,
        }
    }

    #[inline]
    pub const fn is_blade(self) -> bool {
        matches!(self, Self::Spike | Self::Mandible)
    }

    #[inline]
    pub const fn weight(self) -> f32 {
        match self {
            Self::Spike => 0.22,
            Self::Mandible => 0.20,
            Self::Flagellum => 0.04,
            Self::Jet => 0.14,
            Self::Toxin => 0.16,
            Self::Shock => 0.18,
            Self::Armor => 0.58,
            Self::Sucker => 0.12,
            Self::Limb => 0.16,
            Self::Ocellus => 0.08,
            Self::Needler => 0.15,
            Self::Reflexor => 0.12,
            Self::Vacuole => 0.16,
            Self::Plastid => 0.07,
        }
    }

    #[inline]
    pub const fn dna_cost(self) -> f32 {
        match self {
            Self::Spike => 18.0,
            Self::Mandible => 18.0,
            Self::Flagellum => 14.0,
            Self::Jet => 22.0,
            Self::Toxin => 24.0,
            Self::Shock => 26.0,
            Self::Armor => 22.0,
            Self::Sucker => 20.0,
            Self::Limb => 26.0,
            Self::Ocellus => 16.0,
            Self::Needler => 28.0,
            Self::Reflexor => 22.0,
            Self::Vacuole => 26.0,
            Self::Plastid => 18.0,
        }
    }

    #[inline]
    pub const fn max_hp(self, level: u8) -> f32 {
        let lv = if level > 1 { (level - 1) as f32 } else { 0.0 };
        match self {
            Self::Armor => 56.0 + lv * 28.0,
            Self::Spike | Self::Mandible => 36.0 + lv * 18.0,
            _ => 26.0 + lv * 14.0,
        }
    }

    pub const fn lifespan(self) -> (f32, f32) {
        match self {
            Self::Spike => (1.20, 0.65),
            Self::Needler => (1.10, 0.88),
            Self::Armor => (1.10, 0.80),
            Self::Flagellum => (1.0, 1.0),
            Self::Mandible => (1.0, 1.40),
            Self::Limb => (0.90, 1.60),
            _ => (0.95, 1.45),
        }
    }

    #[inline]
    pub const fn block_arc(self) -> f32 {
        match self {
            Self::Armor => 0.82,
            Self::Spike | Self::Mandible => 0.52,
            _ => 0.46,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OrganSlot {
    pub kind: OrganKind,
    pub level: u8,
    pub angle_offset: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub used: f32,
}

impl OrganSlot {
    pub fn new(kind: OrganKind, level: u8, angle_offset: f32) -> Self {
        let m = kind.max_hp(level);
        Self {
            kind,
            level,
            angle_offset,
            hp: m,
            max_hp: m,
            used: 0.0,
        }
    }

    pub fn potency(&self) -> f32 {
        let (fresh, worn) = self.kind.lifespan();
        fresh + (worn - fresh) * self.used
    }

    pub fn power(&self) -> f32 {
        self.level as f32 * self.potency()
    }

    pub fn mass(&self) -> f32 {
        self.kind.weight() * (1.0 + (self.level as f32 - 1.0) * 0.45)
    }

    pub fn wear(&mut self, effort: f32) {
        self.used = (self.used + effort).min(1.0);
    }

    pub fn upgrade(&mut self) {
        self.level += 1;
        self.max_hp = self.kind.max_hp(self.level);
        self.hp = self.max_hp;
    }

    #[inline]
    pub fn hp_ratio(&self) -> f32 {
        if self.max_hp > 0.0 {
            (self.hp / self.max_hp).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PrimitiveSpecies {
    Photocyte = 0,
    Flagellate = 1,
    Scavenger = 2,
    Parasite = 3,
    PlayerClone = 4,
}

impl PrimitiveSpecies {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Photocyte,
            1 => Self::Flagellate,
            2 => Self::Scavenger,
            3 => Self::Parasite,
            _ => Self::PlayerClone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GameMode {
    Ffa = 0,
    Teams = 1,
    Coop = 2,
    Duel = 3,
}

impl GameMode {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Ffa,
            1 => Self::Teams,
            2 => Self::Coop,
            _ => Self::Duel,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MatchPhase {
    PlanktonRush = 0,
    Escalation = 1,
    DryingPuddle = 2,
    Finished = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PickupKind {
    Biomass = 0,
    TornOrgan = 1,
    Flesh = 2,
    Heal = 3,
}

impl PickupKind {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Biomass,
            1 => Self::TornOrgan,
            2 => Self::Flesh,
            _ => Self::Heal,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerInput {
    pub move_x: f32,
    pub move_z: f32,
    pub aim_x: f32,
    pub aim_z: f32,
    pub jet: bool,
    pub shock: bool,
    pub toxin_bomb: bool,
    pub depth_delta: i8,
    pub mitosis: bool,
    pub tether_toggle: bool,
    pub cocoon: bool,
    pub chirp: bool,
    pub parry: bool,
    pub inhale: bool,
    pub absorb: bool,
    pub free_move: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SimEvent {
    pub kind: u8,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub param_a: f32,
    pub param_b: f32,
}

pub const EVENT_SHOCK_ARC: u8 = 1;
pub const EVENT_ACID_BURST: u8 = 2;
pub const EVENT_CHITIN_CRACK: u8 = 3;
pub const EVENT_JET_BURST: u8 = 4;
pub const EVENT_DEPTH_SHIFT: u8 = 5;
pub const EVENT_ORGAN_PICKUP: u8 = 6;
pub const EVENT_MITOSIS: u8 = 7;
pub const EVENT_CHIRP: u8 = 8;
pub const EVENT_METEOR_DROP: u8 = 9;
pub const EVENT_CELL_DEATH: u8 = 10;
pub const EVENT_TONGUE_LATCH: u8 = 11;
pub const EVENT_BLOCK_CLANG: u8 = 12;
pub const EVENT_ORGAN_BREAK: u8 = 13;
pub const EVENT_PIERCE: u8 = 14;
pub const EVENT_ENGULF: u8 = 15;
pub const EVENT_BITE: u8 = 16;
pub const EVENT_RUPTURE: u8 = 17;
pub const EVENT_TONGUE_LAUNCH: u8 = 18;
pub const EVENT_DASH: u8 = 19;
pub const EVENT_PARRY: u8 = 20;
pub const EVENT_BLAST: u8 = 21;
pub const EVENT_STORM: u8 = 22;
pub const EVENT_CASCADE: u8 = 23;
pub const EVENT_DART: u8 = 24;
pub const EVENT_DEFLECT: u8 = 25;
pub const EVENT_MUTATED: u8 = 26;
pub const EVENT_OFFER: u8 = 27;
pub const EVENT_CRUSH: u8 = 28;
pub const EVENT_SHATTER: u8 = 29;
pub const EVENT_HAPPENING: u8 = 30;
pub const EVENT_BOSS: u8 = 31;
pub const EVENT_GRAB: u8 = 32;
pub const EVENT_COLLAPSE: u8 = 33;
pub const EVENT_RUMBLE: u8 = 34;
pub const EVENT_ERUPT: u8 = 35;
pub const EVENT_COUNT: usize = 36;

impl SimEvent {
    pub fn at(kind: u8, pos: Vec2, y: f32, param_a: f32, param_b: f32) -> Self {
        Self { kind, x: pos.x, y, z: pos.y, param_a, param_b }
    }
}

pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
    }

    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    #[inline]
    pub fn usize(&mut self, bound: usize) -> usize {
        (self.next_u64() as usize) % bound.max(1)
    }
}
