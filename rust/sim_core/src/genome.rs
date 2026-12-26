use crate::types::*;
use crate::world::{wrap_angle, PlayerCell, WorldSim};

pub const MAX_MUTATIONS: usize = 3;
const FIRST_OFFER: f32 = 30.0;
const OFFER_EVERY: f32 = 48.0;
const OFFER_LASTS: f32 = 26.0;
const SALE_LASTS: f32 = 45.0;
const SALE_PRICE: f32 = 0.5;
const UPGRADE_MARKUP: f32 = 0.35;
const RESALE: f32 = 0.5;
pub const CARRY_ARC: f32 = 0.26;
const FAMILIAR_ODDS: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Synergy {
    LiveShell,
    StormCloud,
    Surge,
    Harpoon,
    VenomFangs,
    ThornShell,
    Photovolt,
    Monsoon,
    Railgun,
    Battering,
    HunterEye,
    Regrowth,
    Flail,
    Undertow,
    Bastion,
}

impl Synergy {
    pub const ALL: [Self; 15] = [
        Self::LiveShell, Self::StormCloud, Self::Surge, Self::Harpoon, Self::VenomFangs, Self::ThornShell, Self::Photovolt,
        Self::Monsoon, Self::Railgun, Self::Battering, Self::HunterEye, Self::Regrowth, Self::Flail, Self::Undertow, Self::Bastion,
    ];

    fn recipe(self) -> Option<(OrganKind, &'static [OrganKind], f32)> {
        use OrganKind::*;
        Some(match self {
            Self::LiveShell => (Shock, &[Armor], LIVE_ARC),
            Self::StormCloud => (Shock, &[Toxin], ANYWHERE),
            Self::Harpoon => (Sucker, &[Spike], ANYWHERE),
            Self::VenomFangs => (Toxin, &[Spike, Mandible], 0.8),
            Self::ThornShell => (Spike, &[Armor], 0.8),
            Self::Photovolt => (Plastid, &[Shock], ANYWHERE),
            Self::Monsoon => (Vacuole, &[Toxin], ANYWHERE),
            Self::Railgun => (Shock, &[Needler], ANYWHERE),
            Self::Battering => (Armor, &[Jet], ANYWHERE),
            Self::HunterEye => (Ocellus, &[Needler], ANYWHERE),
            Self::Regrowth => (Plastid, &[Armor], ANYWHERE),
            Self::Undertow => (Vacuole, &[Mandible], ANYWHERE),
            Self::Bastion => (Reflexor, &[Vacuole], ANYWHERE),
            Self::Surge | Self::Flail => return None,
        })
    }

    pub fn link(self, organs: &[OrganSlot]) -> Option<(usize, usize)> {
        let (from, to, arc) = self.recipe()?;
        let slots = 0..organs.len();
        let pairs = slots.clone().flat_map(|a| slots.clone().map(move |b| (a, b)));
        let gap = |&(a, b): &(usize, usize)| wrap_angle(organs[a].angle_offset - organs[b].angle_offset).abs();
        let grown_in = |slot: usize| self != Self::LiveShell || carrier(organs, slot).is_none();
        pairs
            .filter(|pair| organs[pair.0].kind == from && to.contains(&organs[pair.1].kind) && gap(pair) < arc && grown_in(pair.0))
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    fn wired(self, organs: &[OrganSlot]) -> bool {
        match self {
            Self::Surge => organs.iter().filter(|o| o.kind == OrganKind::Flagellum).count() >= 4,
            Self::Flail => (0..organs.len()).any(|i| organs[i].kind.is_blade() && carrier(organs, i).is_some()),
            _ => self.link(organs).is_some(),
        }
    }

    pub fn found_in(organs: &[OrganSlot]) -> u16 {
        Self::ALL.into_iter().filter(|s| s.wired(organs)).fold(0, |bits, s| bits | 1 << s as u16)
    }
}

pub const LIVE_ARC: f32 = 0.9;
const ANYWHERE: f32 = core::f32::consts::TAU;

pub fn portable(kind: OrganKind) -> bool {
    !matches!(kind, OrganKind::Limb | OrganKind::Flagellum)
}

pub fn carrier(organs: &[OrganSlot], slot: usize) -> Option<usize> {
    let carried = organs[slot];
    if !portable(carried.kind) {
        return None;
    }
    let near = |i: usize, o: &OrganSlot| i != slot && wrap_angle(o.angle_offset - carried.angle_offset).abs() < CARRY_ARC;
    let limb = organs.iter().enumerate().position(|(i, o)| o.kind == OrganKind::Limb && near(i, o))?;
    let first = organs.iter().enumerate().position(|(i, o)| {
        portable(o.kind)
            && wrap_angle(o.angle_offset - organs[limb].angle_offset).abs() < CARRY_ARC
            && i <= slot
    });
    (first == Some(slot)).then_some(limb)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mutation {
    Serrated,
    Glutton,
    TwinScrew,
    Cavitation,
    Neurotoxin,
    ChainLightning,
    Keratin,
    Barbs,
    LongArm,
    ThirdEye,
    Volley,
    Mirror,
    EventHorizon,
    DeepRoots,
    Gigantism,
    Berserk,
    Leech,
    Featherweight,
}

impl Mutation {
    pub const ALL: [Self; 18] = [
        Self::Serrated, Self::Glutton, Self::TwinScrew, Self::Cavitation, Self::Neurotoxin, Self::ChainLightning, Self::Keratin,
        Self::Barbs, Self::LongArm, Self::ThirdEye, Self::Volley, Self::Mirror, Self::EventHorizon, Self::DeepRoots,
        Self::Gigantism, Self::Berserk, Self::Leech, Self::Featherweight,
    ];

    pub const fn organ(self) -> Option<OrganKind> {
        if (self as usize) < OrganKind::COUNT { Some(OrganKind::ALL[self as usize]) } else { None }
    }
}

#[derive(Clone, Debug)]
pub struct Genome {
    pub synergies: u16,
    pub mutations: Vec<Mutation>,
    pub offer: Option<Mutation>,
    pub offer_timer: f32,
    pub sale: Option<OrganKind>,
    pub sale_timer: f32,
}

impl Default for Genome {
    fn default() -> Self {
        Self { synergies: 0, mutations: Vec::new(), offer: None, offer_timer: FIRST_OFFER, sale: None, sale_timer: 0.0 }
    }
}

impl PlayerCell {
    pub fn wired(&self, synergy: Synergy) -> bool {
        self.genome.synergies & 1 << synergy as u16 != 0
    }

    pub fn mutated(&self, mutation: Mutation) -> bool {
        self.genome.mutations.contains(&mutation)
    }

    pub fn price(&self, kind: OrganKind, angle: f32) -> f32 {
        let copies = self.organs.iter().filter(|o| o.kind == kind).count() as f32;
        let markup = match self.merge_target(kind, angle) {
            Some(slot) => UPGRADE_MARKUP * self.organs[slot].level as f32,
            None => kind.glut() * copies * (copies + 1.0) * 0.5,
        };
        let sale = if self.genome.sale == Some(kind) { SALE_PRICE } else { 1.0 };
        (kind.dna_cost() * (1.0 + markup) * sale).round()
    }

    pub fn resale(&self, slot: usize) -> f32 {
        let o = &self.organs[slot];
        let paid: f32 = (0..o.level).map(|k| o.kind.dna_cost() * (1.0 + UPGRADE_MARKUP * k as f32)).sum();
        let rebuilding = self.genome.sale.is_some_and(|kind| kind != o.kind);
        paid * if rebuilding { 1.0 } else { RESALE }
    }

    pub(crate) fn absorb(&mut self) -> Option<Mutation> {
        let mutation = self.genome.offer.take()?;
        self.genome.offer_timer = OFFER_EVERY;
        if self.genome.mutations.len() == MAX_MUTATIONS {
            self.genome.mutations.remove(0);
        }
        self.genome.mutations.push(mutation);
        self.genome.sale = mutation.organ();
        self.genome.sale_timer = if self.genome.sale.is_some() { SALE_LASTS } else { 0.0 };
        self.recompute_derived();
        Some(mutation)
    }
}

impl WorldSim {
    pub(crate) fn step_genomes(&mut self, dt: f32) {
        for idx in 0..self.players.len() {
            let p = &mut self.players[idx];
            if !p.alive || p.boss.is_some() {
                continue;
            }
            p.genome.sale_timer = (p.genome.sale_timer - dt).max(0.0);
            if p.genome.sale_timer == 0.0 {
                p.genome.sale = None;
            }
            if p.input.absorb {
                if let Some(mutation) = p.absorb() {
                    self.events.push(SimEvent::at(EVENT_MUTATED, p.pos, p.y, p.peer_id as f32, mutation as u8 as f32));
                }
                continue;
            }
            p.genome.offer_timer -= dt;
            if p.genome.offer_timer > 0.0 {
                continue;
            }
            if p.genome.offer.take().is_some() {
                p.genome.offer_timer = OFFER_EVERY - OFFER_LASTS;
            } else {
                self.offer(idx);
            }
        }
    }

    pub(crate) fn offer(&mut self, idx: usize) {
        let familiar = self.rng.next_f32() < FAMILIAR_ODDS;
        let p = &self.players[idx];
        let known = |m: &Mutation| m.organ().is_none_or(|kind| p.organs.iter().any(|o| o.kind == kind));
        let pool: Vec<Mutation> = Mutation::ALL.into_iter().filter(|m| !p.mutated(*m) && known(m) == familiar).collect();
        let mutation = pool[self.rng.usize(pool.len())];
        let p = &mut self.players[idx];
        p.genome.offer = Some(mutation);
        p.genome.offer_timer = OFFER_LASTS;
        self.events.push(SimEvent::at(EVENT_OFFER, p.pos, p.y, p.peer_id as f32, mutation as u8 as f32));
    }
}
