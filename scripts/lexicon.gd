extends RefCounted
class_name Lexicon

enum Synergy {
	LIVE_SHELL, STORM_CLOUD, SURGE, HARPOON, VENOM_FANGS, THORN_SHELL, PHOTOVOLT, MONSOON,
	RAILGUN, BATTERING_RAM, HUNTERS_EYE, REGROWTH, FLAIL, UNDERTOW, BASTION,
}

const ORGANS := [
	["Spike", "Momentum blade: harmless nose-to-nose, lethal on high-speed lunges and flank strikes."],
	["Jaws", "Latches onto prey and rips massive chunks out of their membrane, healing you."],
	["Flagellum", "Tail thrust and whip-lunge: stack more tails for real top speed and bursts."],
	["Siphon", "SPACE bursts away from the nozzle."],
	["Toxin", "Sprays corrosive acid that rapidly melts enemy Armor plates and ignites violently on Shock."],
	["Shock organ", "LMB jolts everyone close. Stronger in a hand."],
	["Armor", "Softens blows on its side until it shatters."],
	["Sucker", "Grappling proboscis: yank prey in, drain flesh, or latch onto rocks to slingshot around corners."],
	["Stalk", "Flexible arm toward your cursor: useless bare, so graft any organ, even Armor, to aim, shield or whip it."],
	["Eye", "See farther. Every blade cuts deeper."],
	["Needler", "Fast precision needles toward your cursor that chip and slow rushers but bounce off Armor plates."],
	["Mirror fan", "SHIFT just before a hit, then riposte."],
	["Vacuole", "Hold to pull foes in and stun on collapse; release early to blast enemies and reflect darts."],
	["Chloroplast", "Feeds on light, best near the surface."],
]
const SYNERGIES := [
	["Live shell", [5, 6], "The charged shell burns to the touch."],
	["Storm cloud", [4, 5], "A spark ignites the whole cloud."],
	["Surge", [2, 2, 2, 2], "Four tails: lunges cut far deeper."],
	["Harpoon", [7, 0], "Stab what you hooked for double."],
	["Venom fangs", [4, 0], "Every wound keeps poisoning."],
	["Thorn shell", [0, 6], "Blocked blows stab back."],
	["Photovolt", [13, 5], "Light recharges the coils faster."],
	["Monsoon", [12, 4], "Vacuole blasts hurl acid."],
	["Railgun", [10, 5], "Needles pierce plates and stagger."],
	["Battering ram", [6, 3], "Siphon burst, plate first."],
	["Hunter's eye", [9, 10], "Needles bend toward prey."],
	["Regrowth", [13, 6], "Light mends the plates."],
	["Flail", [8, 0], "Swing the cursor, then strike."],
	["Undertow", [12, 1], "Bites twice as deep into the stunned."],
	["Bastion", [11, 12], "A parry lets out a shockwave."],
]
const MUTATIONS := [
	["Serrated edge", "Spikes stay sharp and cut a quarter deeper."],
	["Glutton", "Bites heal you."],
	["Twin screw", "Tails push harder."],
	["Cavitation", "Siphon bursts blast whoever is behind you."],
	["Neurotoxin", "Your acid slows whoever swims in it."],
	["Chain lightning", "Discharges jump to two more targets."],
	["Keratin", "Plates slowly mend themselves."],
	["Barbs", "The sucker drinks almost twice as fast."],
	["Long arm", "Stalks reach half again as far."],
	["Third eye", "Eyes find weak spots twice as well."],
	["Volley", "Needlers shoot three at once."],
	["Mirror skin", "A longer, harder parry."],
	["Maelstrom", "The vacuole pulls and blasts much wider."],
	["Deep roots", "Chloroplasts work at any depth."],
	["Gigantism", "A bigger, tougher, slower body."],
	["Berserk", "Deal a quarter more, take a little more."],
	["Leech", "Every wound you deal feeds you."],
	["Featherweight", "Lighter, quicker, more fragile."],
]
const HAPPENINGS: Array[String] = ["Marine snow", "Parasite swarm", "Riptide", "Red tide", "Venting seabed"]
const BOSSES: Array[String] = ["The Matriarch", "The Dynamo", "The Maw"]
const BLUNTING := [CreatureVisual.Organ.SPIKE, CreatureVisual.Organ.NEEDLER, CreatureVisual.Organ.ARMOR]


static func wired(synergies: int, synergy: Synergy) -> bool:
	return synergies & 1 << synergy != 0


static func pair(synergy: int) -> Array:
	return SYNERGIES[synergy][1].slice(0, 2)


static func condition(kind: int, level: int, used: float) -> String:
	var spent := roundi(used * 100.0)
	return "Level %d" % level + ("" if spent == 0 else ", %d%% %s" % [spent, "worn" if kind in BLUNTING else "matured"])
