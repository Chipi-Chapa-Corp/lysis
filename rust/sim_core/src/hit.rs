use crate::body::NODES;
use crate::combat::Harm;
use crate::genome::carrier;
use crate::types::*;
use crate::world::*;
use core::f32::consts::{PI, TAU};

const KNEE: f32 = 0.18;
const CEILING: f32 = 0.36;
const BURST_SECONDS: f32 = 0.5;
const DEEPER: f32 = 1.5;
const DEEPER_BY: f32 = 2.0;
const FLESH: f32 = 1.25;
const THROUGH_ORGAN: f32 = 1.05;
const ORGAN_SHRED: f32 = 1.10;
const DUEL_ORGAN_SHRED: f32 = 0.35;
const ROOT_GUARD_ARC: f32 = 0.48;
const ROOT_TOUGHNESS: f32 = 0.35;
const MIN_CRACK: f32 = 0.3;
pub const MAX_WOUNDS: usize = 8;
const CLOSED: f32 = 1e-3;
const UPROOTED: f32 = DETACH_WOUND;
const CORE_EXPOSED: f32 = 0.78;
const CORE_BREACHED: f32 = 0.98;
const BREACHING_BLOW: f32 = 18.0;
const CHEWED: f32 = 0.75;
const CHEWED_SHARE: f32 = 0.65;
const WOUND_TOLL: f32 = 0.85;
const LAST_BREATH: f32 = 12.0;
pub(crate) const FAN_ARC: f32 = 0.96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Blade(OrganKind),
    Hand(OrganKind),
    Grip,
    Ram,
    Shell,
    Bolt,
    Wave,
    Slam,
    Dart,
    Counter,
}

impl Origin {
    const fn reload(self) -> f32 {
        match self {
            Self::Blade(_) => 0.25,
            Self::Hand(_) => 0.45,
            Self::Grip => 3.0,
            Self::Ram => 1.3,
            Self::Shell => 1.05,
            Self::Bolt | Self::Wave => 0.3,
            Self::Slam => 0.8,
            Self::Dart | Self::Counter => 0.0,
        }
    }

    const fn parryable(self) -> bool {
        !matches!(self, Self::Shell | Self::Slam | Self::Counter)
    }
}

impl Harm {
    const fn edged(self) -> bool {
        matches!(self, Self::Pierce | Self::Bite | Self::Dart)
    }

    const fn cavity(self, duel: bool) -> f32 {
        match self {
            Self::Pierce if duel => 2.50,
            Self::Dart if duel => 2.25,
            Self::Bite if duel => 12.5,
            _ if duel => 1.40,
            Self::Bite => 60.0,
            Self::Pierce | Self::Dart => 1.925,
            _ => 1.225,
        }
    }

    const fn plate_leak(self) -> f32 {
        if self.edged() { 0.30 } else { 0.45 }
    }

    pub(crate) const fn plate_shred(self) -> f32 {
        match self {
            Self::Pierce | Self::Bite => 1.15,
            Self::Dart => 1.10,
            Self::Crush => 0.60,
            Self::Blast => 0.50,
            Self::Shock => 0.35,
            Self::Venom => 3.5,
            Self::Drain => 0.85,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bruise {
    peer: i32,
    origin: Origin,
    force: f32,
    age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wound {
    pub angle: f32,
    pub severity: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Blow {
    pub attacker: usize,
    pub victim: usize,
    pub origin: Origin,
    pub harm: Harm,
    pub force: f32,
    pub at: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Verdict {
    Ignored,
    Parried,
    Blocked(f32),
    Landed(f32),
}

pub(crate) fn temper(share: f32) -> f32 {
    let over = (share - KNEE).max(0.0);
    share.min(KNEE) + (CEILING - KNEE) * (1.0 - (-over / (CEILING - KNEE)).exp())
}

fn wound_at_mount(wounds: &[f32; NODES], mount: f32) -> f32 {
    let at = mount.rem_euclid(TAU) / TAU * NODES as f32;
    let (node, next) = (at as usize % NODES, (at as usize + 1) % NODES);
    wounds[node] + (wounds[next] - wounds[node]) * at.fract()
}

impl PlayerCell {
    pub fn fans(&self) -> impl Iterator<Item = f32> + '_ {
        let reflexors = (0..self.organs.len()).filter(|&slot| self.organs[slot].kind == OrganKind::Reflexor);
        let nose = reflexors.clone().next().is_none().then_some(self.heading);
        reflexors.map(|slot| (self.socket(slot).at - self.pos).angle()).chain(nose)
    }

    pub fn deflects(&self, from: Vec2) -> bool {
        let toward = (from - self.pos).angle();
        self.parry > 0.0 && self.fans().any(|fan| wrap_angle(fan - toward).abs() < FAN_ARC)
    }

    pub(crate) fn age_bruises(&mut self, dt: f32) {
        self.bruises.iter_mut().for_each(|b| b.age += dt);
        self.bruises.retain(|b| b.age < b.origin.reload().max(BURST_SECONDS));
    }

    fn felt(&self, peer: i32, origin: Origin) -> f32 {
        let same = |b: &&Bruise| b.peer == peer && b.origin == origin && b.age < origin.reload();
        self.bruises.iter().filter(same).map(|b| b.force).fold(0.0, f32::max)
    }

    fn absorb_force(&self, peer: i32, felt: f32, force: f32) -> f32 {
        let recent = self.bruises.iter().filter(|b| b.peer == peer).map(|b| b.force * (1.0 - b.age / BURST_SECONDS).max(0.0));
        let before = recent.sum::<f32>().max(felt);
        self.max_hp * (temper((before - felt + force) / self.max_hp) - temper(before / self.max_hp))
    }

    pub(crate) fn endure(&mut self, force: f32, harm: Harm, from: Vec2) {
        if self.grace == 0.0 {
            let mount = self.body.nearest_surface(from).mount();
            self.hp -= force * if self.find_covering_organ(mount, true, false).is_some() { harm.plate_leak() } else { 1.0 };
        }
    }

    fn gash(&mut self, angle: f32, damage: f32) {
        if self.wounds.len() == MAX_WOUNDS {
            let faintest = (0..MAX_WOUNDS).min_by(|&a, &b| self.wounds[a].severity.total_cmp(&self.wounds[b].severity)).unwrap();
            self.wounds.remove(faintest);
        }
        self.wounds.push(Wound { angle, severity: damage / self.max_hp });
    }

    pub(crate) fn mend(&mut self, amount: f32) {
        let missing = self.max_hp - self.hp;
        self.hp = (self.hp + amount).min(self.max_hp);
        let left = (self.max_hp - self.hp) / missing;
        self.wounds.iter_mut().for_each(|w| w.severity *= left);
        self.wounds.retain(|w| w.severity > CLOSED);
    }

    fn devastated(&self) -> bool {
        self.body.wounds.iter().filter(|&&depth| depth > CHEWED).count() as f32 >= NODES as f32 * CHEWED_SHARE
    }

    fn integrity(&self) -> f32 {
        let deepest = self.body.wounds.iter().copied().fold(0.0, f32::max);
        (self.max_hp * (1.0 - deepest * WOUND_TOLL)).max(LAST_BREATH)
    }

    fn root_mount(&self, slot: usize) -> f32 {
        self.organs[carrier(&self.organs, slot).unwrap_or(slot)].angle_offset
    }

    fn root_cushion(&self, mount: f32) -> f32 {
        (0..self.organs.len())
            .filter(|&slot| self.organs[slot].kind != OrganKind::Armor)
            .map(|slot| wrap_angle(mount - self.root_mount(slot)).abs())
            .filter(|&dist| dist < ROOT_GUARD_ARC)
            .map(|dist| ROOT_TOUGHNESS + (1.0 - ROOT_TOUGHNESS) * (0.5 - 0.5 * (PI * dist / ROOT_GUARD_ARC).cos()))
            .fold(1.0, f32::min)
    }

    fn uproot(&mut self) -> Vec<(OrganKind, f32)> {
        let loose: Vec<usize> = (0..self.organs.len()).filter(|&slot| wound_at_mount(&self.body.wounds, self.root_mount(slot)) >= UPROOTED).collect();
        let torn: Vec<_> = loose.into_iter().rev().map(|slot| self.organs.remove(slot)).map(|o| (o.kind, self.heading + o.angle_offset)).collect();
        if !torn.is_empty() {
            self.recompute_derived();
        }
        torn
    }

    fn cover(&self, mount: f32, harm: Harm) -> (f32, Option<usize>) {
        if let Some(plate) = self.find_covering_organ(mount, true, false) {
            return (harm.plate_leak(), Some(plate));
        }
        match self.find_covering_organ(mount, false, false) {
            _ if !harm.edged() => (1.0, None),
            Some(organ) => (THROUGH_ORGAN, Some(organ)),
            None => (FLESH, None),
        }
    }
}

impl WorldSim {
    pub(crate) fn deliver(&mut self, blow: Blow) -> Verdict {
        let Blow { attacker, victim, origin, harm, force, at } = blow;
        let v = &self.players[victim];
        if !v.alive || v.grace > 0.0 || self.are_friends(attacker, victim) {
            return Verdict::Ignored;
        }
        let mount = v.body.nearest_surface(at).mount();
        let raw = force * self.heat(victim, attacker, harm);
        let (share, struck) = v.cover(mount, harm);
        let plated = struck.is_some_and(|slot| v.organs[slot].kind == OrganKind::Armor);
        let peer = self.players[attacker].peer_id;
        let felt = v.felt(peer, origin);
        let force = raw * share;
        if felt > 0.0 && force < felt * DEEPER + DEEPER_BY {
            return Verdict::Ignored;
        }
        let parried = origin.parryable() && v.deflects(at);
        let dealt = v.absorb_force(peer, felt, force);
        let duel = self.mode == GameMode::Duel;
        let v = &mut self.players[victim];
        v.bruises.retain(|b| b.peer != peer || b.origin != origin);
        v.bruises.push(Bruise { peer, origin, force, age: 0.0 });
        if parried {
            self.repel(victim, attacker, at, raw);
            return Verdict::Parried;
        }
        let before = wound_at_mount(&v.body.wounds, mount);
        if !plated {
            v.gash(mount, dealt);
            let cushion = if duel { v.root_cushion(mount) } else { 1.0 };
            v.body.wound(mount, harm.cavity(duel) * dealt / v.max_hp * cushion);
        }
        if duel {
            let after = wound_at_mount(&v.body.wounds, mount);
            let pierced = !plated && (before >= CORE_EXPOSED || after >= CORE_BREACHED && dealt >= BREACHING_BLOW);
            let lysed = v.hp <= 0.0 || pierced || v.devastated();
            v.hp = if lysed { 0.0 } else { v.hp.min(v.integrity()) };
        } else {
            v.hp -= dealt;
        }
        v.hit_flash = v.hit_flash.max((dealt * 0.08).clamp(0.25, 1.0));
        let shred = raw * harm.plate_shred();
        if plated {
            let deep = shred / v.organs[struck.unwrap()].max_hp;
            v.body.crack(mount, if harm.edged() { deep.max(MIN_CRACK) } else { deep });
        }
        let organ_wear = if plated { shred } else if duel { raw * DUEL_ORGAN_SHRED } else { raw * ORGAN_SHRED };
        let broken = struck.and_then(|slot| v.damage_organ_at(slot, organ_wear));
        let torn = if plated { Vec::new() } else { v.uproot() };
        self.credit(victim, attacker, dealt, harm);
        let ledger = &mut self.players[attacker].ledger;
        match origin {
            Origin::Hand(OrganKind::Limb) | Origin::Grip => ledger.by_fist += dealt,
            Origin::Hand(_) => ledger.by_held_tool += dealt,
            _ => {}
        }
        broken.into_iter().chain(torn).for_each(|organ| self.shed(victim, Some(organ)));
        if plated { Verdict::Blocked(dealt) } else { Verdict::Landed(dealt) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::FRAC_PI_2;
    use OrganKind::*;

    fn ring(hide: &[(OrganKind, f32)]) -> WorldSim {
        let mut sim = WorldSim::new(5, GameMode::Ffa);
        for peer in 1..=3 {
            sim.add_player(peer, false, peer as u8);
        }
        let v = &mut sim.players[0];
        v.organs = hide.iter().map(|&(kind, at)| OrganSlot::new(kind, 1, at)).collect();
        (v.pos, v.heading, v.grace) = (Vec2::ZERO, 0.0, 0.0);
        v.recompute_derived();
        v.regrow_body();
        v.hp = v.max_hp;
        sim
    }

    fn hit(sim: &mut WorldSim, attacker: usize, origin: Origin, harm: Harm, force: f32, from: f32) -> Verdict {
        let at = sim.players[0].body.mount_point(from);
        sim.deliver(Blow { attacker, victim: 0, origin, harm, force, at })
    }

    const SOURCES: [(Origin, Harm); 9] = [
        (Origin::Blade(Spike), Harm::Pierce),
        (Origin::Hand(Limb), Harm::Crush),
        (Origin::Grip, Harm::Crush),
        (Origin::Ram, Harm::Crush),
        (Origin::Shell, Harm::Shock),
        (Origin::Bolt, Harm::Shock),
        (Origin::Wave, Harm::Blast),
        (Origin::Slam, Harm::Crush),
        (Origin::Dart, Harm::Dart),
    ];

    #[test]
    fn a_newborn_shield_stops_every_source() {
        for (origin, harm) in SOURCES {
            let mut sim = ring(&[(Flagellum, PI)]);
            sim.players[0].grace = 1.0;
            assert_eq!(hit(&mut sim, 1, origin, harm, 30.0, 0.0), Verdict::Ignored, "{origin:?}");
        }
        let mut sim = ring(&[(Flagellum, PI)]);
        sim.players[0].grace = 1.0;
        assert_eq!(sim.harm(0, 1, 30.0, Harm::Venom), 0.0);
    }

    #[test]
    fn one_rivals_blow_never_shields_from_another_rival_or_another_weapon() {
        let mut sim = ring(&[(Flagellum, PI)]);
        let landed = |v: Verdict| matches!(v, Verdict::Landed(_));
        assert!(landed(hit(&mut sim, 1, Origin::Blade(Spike), Harm::Pierce, 10.0, 0.0)));
        assert_eq!(hit(&mut sim, 1, Origin::Blade(Spike), Harm::Pierce, 10.0, 0.0), Verdict::Ignored);
        assert!(landed(hit(&mut sim, 2, Origin::Blade(Spike), Harm::Pierce, 10.0, 0.0)));
        assert!(landed(hit(&mut sim, 1, Origin::Hand(Limb), Harm::Crush, 4.0, 0.0)));
    }

    #[test]
    fn a_stronger_blow_always_hurts_more_but_never_half_a_cell() {
        let shares: Vec<f32> = (0..200).map(|i| temper(i as f32 * 0.01)).collect();
        assert!(shares.windows(2).all(|w| w[1] >= w[0]));
        assert_eq!(temper(0.15), 0.15);
        assert!(temper(0.6) > temper(0.3) + 0.05 && temper(50.0) <= CEILING);
        let mut sim = ring(&[(Flagellum, PI)]);
        for (origin, harm) in SOURCES {
            hit(&mut sim, 1, origin, harm, 400.0, 0.0);
        }
        assert!(sim.players[0].hp > sim.players[0].max_hp * 0.5, "one rival burst down to {}", sim.players[0].hp_ratio());
    }

    #[test]
    fn a_plate_softens_and_pays_for_every_kind_of_blow_on_its_own_side_only() {
        for (origin, harm) in SOURCES {
            let dealt = |from: f32| {
                let mut sim = ring(&[(Armor, FRAC_PI_2), (Flagellum, PI)]);
                let verdict = hit(&mut sim, 1, origin, harm, 12.0, from);
                (verdict, sim.players[0].organs[0].hp_ratio())
            };
            let ((shielded, worn), (open, whole)) = (dealt(FRAC_PI_2), dealt(-FRAC_PI_2));
            let (Verdict::Blocked(less), Verdict::Landed(more)) = (shielded, open) else { panic!("{origin:?}: {shielded:?} {open:?}") };
            assert!(less < more * 0.5 && worn < 1.0 && whole == 1.0, "{origin:?}: {less} of {more}, plate {worn}");
        }
    }

    #[test]
    fn an_edge_breaks_the_organ_it_lands_on_and_no_other() {
        let mut sim = ring(&[(Shock, 0.92), (Toxin, -2.25)]);
        hit(&mut sim, 1, Origin::Blade(Spike), Harm::Pierce, 40.0, 0.92);
        let left = &sim.players[0].organs;
        assert!(left.len() == 1 && left[0].kind == Toxin && left[0].hp == left[0].max_hp, "{left:?}");
    }

    #[test]
    fn a_cell_without_a_reflexor_parries_with_its_nose_only() {
        for hide in [&[][..], &[(Spike, 0.0), (Flagellum, PI)]] {
            for heading in [0.0, 2.5, -PI] {
                let guard = |parry: f32| {
                    let mut sim = ring(hide);
                    (sim.players[0].heading, sim.players[0].parry) = (heading, parry);
                    sim.players[0].regrow_body();
                    sim
                };
                let deflects = |parry: f32, off: f32| guard(parry).players[0].deflects(Vec2::from_angle(heading + off) * 3.0);
                let struck = |from: f32| hit(&mut guard(1.0), 1, Origin::Blade(Spike), Harm::Pierce, 10.0, from);
                for off in [0.0, FAN_ARC - 0.01, 0.01 - FAN_ARC] {
                    assert!(deflects(1.0, off) && !deflects(0.0, off), "{hide:?} heading {heading} off {off}");
                }
                for off in [FAN_ARC + 0.01, -FAN_ARC - 0.01, FRAC_PI_2, -FRAC_PI_2, PI] {
                    assert!(!deflects(1.0, off), "{hide:?} heading {heading} off {off}");
                }
                assert_eq!(struck(0.0), Verdict::Parried, "{hide:?} heading {heading}");
                for from in [FRAC_PI_2, -FRAC_PI_2, PI] {
                    assert!(matches!(struck(from), Verdict::Landed(_)), "{hide:?} heading {heading} from {from}");
                }
            }
        }
    }

    fn joust(blade: OrganKind, speeds: [f32; 2]) -> WorldSim {
        let mut sim = ring(&[(Plastid, 2.4)]);
        sim.obstacles.clear();
        sim.pickups.clear();
        sim.primitives.clear();
        sim.players.truncate(2);
        sim.players[1].organs = vec![OrganSlot::new(blade, 1, 0.0)];
        sim.players[1].recompute_derived();
        for (p, (at, heading, speed)) in sim.players.iter_mut().zip([(4.2, PI, -speeds[1]), (0.0, 0.0, speeds[0])]) {
            (p.pos, p.heading, p.depth, p.y, p.grace) = (Vec2::new(at, 0.0), heading, DepthLayer::Pelagic, 0.0, 0.0);
            p.regrow_body();
            p.vel = Vec2::new(speed, 0.0);
        }
        sim
    }

    fn lost_after(mut sim: WorldSim, ticks: usize) -> f32 {
        (0..ticks).for_each(|_| sim.step(1.0 / 60.0));
        sim.players[0].max_hp - sim.players[0].hp
    }

    #[test]
    fn a_spike_needs_its_owners_speed_to_wound() {
        for speeds in [[2.0, 0.0], [4.4, 0.0], [0.0, 9.0]] {
            let lost = lost_after(joust(Spike, speeds), 60);
            assert!(lost <= 2.0, "blade and victim at {speeds:?} cost {lost}");
        }
        assert!(lost_after(joust(Spike, [13.0, 0.0]), 60) > 12.0);
    }

    #[test]
    fn jaws_hold_on_for_a_moment_feed_and_let_go() {
        let mut sim = joust(Mandible, [8.0, 0.0]);
        sim.players[1].hp *= 0.5;
        let hungry = sim.players[1].hp;
        let mut held = 0;
        for _ in 0..32 {
            sim.step(1.0 / 60.0);
            held += sim.players[1].body.latch.is_some() as usize;
        }
        assert!((16..=24).contains(&held) && sim.players[1].hp > hungry + 1.0, "held {held} ticks, {hungry} -> {}", sim.players[1].hp);
    }

    #[test]
    fn a_harder_blow_tears_out_a_deeper_hole_and_a_bite_the_widest() {
        let torn = |harm: Harm, force: f32| {
            let mut sim = ring(&[(Flagellum, PI)]);
            hit(&mut sim, 1, Origin::Blade(Spike), harm, force, FRAC_PI_2);
            sim.players[0].body.wounds.iter().sum::<f32>()
        };
        let (scratch, stab, bite) = (torn(Harm::Pierce, 4.0), torn(Harm::Pierce, 16.0), torn(Harm::Bite, 16.0));
        assert!(scratch > 0.0 && stab > scratch * 1.4 && bite > stab * 1.15, "{scratch} {stab} {bite}");
    }

    #[test]
    fn a_spark_on_a_poisoned_rival_blows_up_the_cloud_around_it() {
        let burnt = |puffs: usize| {
            let mut sim = joust(Shock, [0.0, 0.0]);
            let at = sim.players[0].pos + Vec2::new(1.5, 0.0);
            (0..puffs).for_each(|_| sim.puff(1, at, Vec2::ZERO, 1.0));
            sim.set_player_input(2, PlayerInput { shock: true, ..Default::default() });
            let hp = sim.players[0].hp;
            sim.step(1.0 / 60.0);
            (hp - sim.players[0].hp, sim.events.iter().any(|e| e.kind == EVENT_STORM))
        };
        let ((spark, calm), (blast, storm)) = (burnt(0), burnt(12));
        assert!(!calm && storm && blast > spark * 1.8, "spark {spark}, storm {storm} {blast}");
    }

    fn duel(hide: &[(OrganKind, f32)]) -> WorldSim {
        let mut sim = ring(hide);
        sim.mode = GameMode::Duel;
        sim
    }

    fn lunge(sim: &mut WorldSim, force: f32, from: f32) -> f32 {
        sim.players[0].bruises.clear();
        match hit(sim, 1, Origin::Blade(Spike), Harm::Pierce, force, from) {
            Verdict::Landed(dealt) => dealt,
            verdict => panic!("the blow at {from} must land, not be {verdict:?}"),
        }
    }

    const LUNGE: f32 = 27.0;
    const JAB: f32 = 8.8;

    #[test]
    fn scattered_outer_hits_never_kill_a_duel_cell_until_the_core_is_breached() {
        let mut sim = duel(&[]);
        let dealt: f32 = [0.0, FRAC_PI_2, PI, -FRAC_PI_2].map(|from| lunge(&mut sim, LUNGE, from)).iter().sum();
        let v = &sim.players[0];
        assert!(dealt > v.max_hp && v.hp > v.max_hp * 0.4, "{dealt} scattered damage left {} of {}", v.hp, v.max_hp);
        sim.step(1.0 / 60.0);
        assert!(sim.players[0].alive);
    }

    #[test]
    fn focused_hits_carve_to_the_core_and_lyse_the_cell() {
        let blows_to_lyse = |force: f32, from: f32| {
            let mut sim = duel(&[]);
            let blows = (1..=8).find(|_| {
                lunge(&mut sim, force, from);
                sim.players[0].hp <= 0.0
            });
            blows.unwrap_or_else(|| panic!("eight blows of {force} at {from} left {}", sim.players[0].hp))
        };
        for step in 0..48 {
            let from = step as f32 * TAU / 48.0;
            let (heavy, light) = (blows_to_lyse(LUNGE, from), blows_to_lyse(JAB, from));
            assert!(heavy == 2 && (4..=5).contains(&light), "at {from}: {heavy} lunges, {light} jabs");
        }
    }

    #[test]
    fn a_lunge_and_a_jab_carve_a_duel_cell_to_the_designed_depth() {
        for (force, damage, depth) in [(LUNGE, 30.0, 0.67), (JAB, 11.0, 0.25)] {
            let mut sim = duel(&[]);
            let dealt = lunge(&mut sim, force, FRAC_PI_2);
            let carved = wound_at_mount(&sim.players[0].body.wounds, FRAC_PI_2);
            assert!((dealt - damage).abs() < 1.0 && (carved - depth).abs() < 0.04, "{dealt} hp carved {carved}");
        }
    }

    #[test]
    fn a_lysed_cell_is_not_revived_by_a_later_blow_of_the_same_tick() {
        let mut sim = duel(&[]);
        (0..3).for_each(|_| { lunge(&mut sim, LUNGE, 0.0); });
        assert_eq!(sim.players[0].hp, 0.0);
        lunge(&mut sim, JAB, PI);
        assert_eq!(sim.players[0].hp, 0.0);
    }

    #[test]
    fn a_cell_chewed_from_all_sides_lyses() {
        let mut sim = duel(&[]);
        sim.players[0].body.wounds = core::array::from_fn(|i| if i < 16 { 0.76 } else { 0.0 });
        lunge(&mut sim, 1.0, -0.5);
        assert_eq!(sim.players[0].hp, 0.0);
    }

    #[test]
    fn carving_tissue_behind_an_organ_physically_detaches_it() {
        for (kind, at) in [(Spike, 0.0), (Flagellum, PI)] {
            for mode in [GameMode::Duel, GameMode::Ffa] {
                let mut sim = ring(&[(Spike, 0.0), (Flagellum, PI)]);
                sim.mode = mode;
                sim.pickups.clear();
                sim.players[0].body.wound(at, UPROOTED - 0.05);
                lunge(&mut sim, JAB, at);
                let v = &sim.players[0];
                assert!(v.organs.len() == 1 && v.organs[0].kind != kind, "{kind:?} floats: {:?}", v.organs);
                assert!(wound_at_mount(&v.body.wounds, at) >= UPROOTED, "the crater must outlive the organ");
                let fallen: Vec<_> = sim.pickups.iter().filter(|k| k.kind == PickupKind::TornOrgan).map(|k| k.organ_kind).collect();
                assert_eq!(fallen, [kind]);
            }
        }
    }

    #[test]
    fn a_limb_torn_off_takes_its_tool_along_and_a_held_tool_never_falls_alone() {
        let armed = |crater: f32| {
            let mut sim = duel(&[(Limb, 0.0), (Shock, 0.2), (Flagellum, PI)]);
            assert_eq!(carrier(&sim.players[0].organs, 1), Some(0));
            sim.pickups.clear();
            sim.players[0].body.wound(crater, 0.6);
            let torn = sim.players[0].uproot();
            (torn.len(), sim.players[0].organs.len())
        };
        assert_eq!(armed(0.0), (2, 1));
        assert_eq!(armed(0.42), (0, 3));
    }

    fn duelist() -> WorldSim {
        duel(&[(Spike, 0.0), (Flagellum, PI)])
    }

    fn keeps_spike(sim: &WorldSim) -> bool {
        sim.players[0].organs.iter().any(|o| o.kind == Spike)
    }

    fn root_wound(sim: &WorldSim) -> f32 {
        wound_at_mount(&sim.players[0].body.wounds, 0.0)
    }

    #[test]
    fn duel_root_flesh_withstands_casual_pokes() {
        for pokes in [&[12.0, 12.0][..], &[30.0]] {
            let mut sim = duelist();
            pokes.iter().for_each(|&force| { lunge(&mut sim, force, 0.0); });
            assert!(keeps_spike(&sim), "{pokes:?} carved {} and tore the spike off", root_wound(&sim));
        }
    }

    #[test]
    fn duel_focused_carving_still_severs_organ() {
        let mut sim = duelist();
        sim.pickups.clear();
        let blows = (1..=5).find(|_| {
            lunge(&mut sim, 30.0, 0.0);
            !keeps_spike(&sim)
        });
        assert!(blows.is_some_and(|blows| blows >= 3) && root_wound(&sim) >= UPROOTED, "{blows:?} blows carved {}", root_wound(&sim));
        assert!(sim.pickups.iter().map(|k| (k.kind, k.organ_kind)).eq([(PickupKind::TornOrgan, Spike)]));
    }

    #[test]
    fn duel_exposed_flank_carves_deep_without_root_cushion() {
        let carved = |from: f32| {
            let mut sim = duelist();
            lunge(&mut sim, 30.0, from);
            wound_at_mount(&sim.players[0].body.wounds, from)
        };
        let (root, flank) = (carved(0.0), carved(FRAC_PI_2));
        assert!(flank > root * 2.8, "flank {flank} against root {root}");
    }

    #[test]
    fn no_surviving_organ_ever_has_unsupported_root() {
        for mode in [GameMode::Duel, GameMode::Ffa] {
            for from in [0.0_f32, 10.0, 20.0, 30.0, 40.0, 50.0].into_iter().flat_map(|off| [off.to_radians(), -off.to_radians()]) {
                let mut sim = ring(&[(Spike, 0.0), (Flagellum, PI)]);
                sim.mode = mode;
                for _ in 0..4 {
                    lunge(&mut sim, LUNGE, from);
                    let v = &sim.players[0];
                    for slot in 0..v.organs.len() {
                        let depth = wound_at_mount(&v.body.wounds, v.root_mount(slot));
                        assert!(depth < UPROOTED, "{mode:?}: {:?} survived with root wound {depth}", v.organs[slot].kind);
                    }
                }
            }
        }
    }
}
