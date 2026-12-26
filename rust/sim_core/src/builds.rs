use crate::types::OrganKind::{self, *};
use crate::instinct::Genes;
use core::f32::consts::{FRAC_PI_2, PI};

pub struct Build {
    pub name: &'static str,
    pub plan: &'static [(OrganKind, f32)],
    pub genes: Genes,
}

pub const BUILDS: [Build; 18] = [
    Build {
        name: "Lancer",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Spike, 0.55), (Jet, 2.6), (Jet, -2.6), (Ocellus, 0.9), (Spike, -0.55)],
        genes: [30, 9, 32, 29, 49, 40, 34, 23, 32, 38, 56, 31, 42, 41, 34, 13, 43, 32],
    },
    Build {
        name: "Bulldog",
        plan: &[(Mandible, 0.0), (Flagellum, PI), (Shock, 0.6), (Flagellum, 2.7), (Mandible, -0.6), (Armor, 1.6), (Armor, -1.6)],
        genes: [60, 12, 28, 0, 41, 45, 37, 37, 21, 21, 46, 14, 55, 44, 46, 36, 32, 23],
    },
    Build {
        name: "Viper",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Toxin, 0.7), (Flagellum, 2.7), (Toxin, -1.2), (Mandible, -0.5), (Jet, -2.6)],
        genes: [9, 0, 71, 0, 32, 20, 37, 53, 30, 39, 60, 16, 39, 40, 40, 34, 22, 38],
    },
    Build {
        name: "Stormcaller",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Shock, 0.6), (Flagellum, 2.7), (Toxin, -0.6), (Armor, -1.7), (Plastid, 1.3), (Toxin, 2.2)],
        genes: [49, 3, 48, 54, 19, 30, 36, 44, 41, 16, 50, 14, 29, 58, 66, 31, 47, 35],
    },
    Build {
        name: "Live wire",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Shock, 1.0), (Armor, FRAC_PI_2), (Spike, 0.5), (Flagellum, 2.7), (Armor, -FRAC_PI_2)],
        genes: [29, 8, 57, 25, 68, 33, 46, 32, 33, 29, 51, 17, 65, 47, 22, 39, 31, 47],
    },
    Build {
        name: "Harpooner",
        plan: &[(Spike, 0.0), (Sucker, 0.55), (Flagellum, PI), (Armor, 1.7), (Flagellum, -2.7), (Sucker, -0.55), (Mandible, 1.1)],
        genes: [27, 1, 74, 39, 47, 40, 19, 33, 34, 13, 72, 16, 75, 56, 43, 33, 37, 28],
    },
    Build {
        name: "Flail knight",
        plan: &[(Spike, 0.5), (Flagellum, PI), (Limb, 0.5), (Armor, -0.8), (Flagellum, 2.7), (Spike, 0.0), (Armor, 1.9)],
        genes: [60, 20, 0, 17, 15, 27, 13, 62, 44, 90, 65, 16, 23, 67, 13, 65, 61, 30],
    },
    Build {
        name: "Gunship",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Needler, 0.4), (Flagellum, 2.7), (Spike, -0.5), (Ocellus, 0.9), (Armor, -1.4)],
        genes: [40, 1, 57, 52, 44, 45, 10, 57, 31, 21, 34, 14, 36, 55, 28, 44, 53, 35],
    },
    Build {
        name: "Railgun",
        plan: &[(Needler, 0.0), (Flagellum, PI), (Spike, -0.5), (Shock, 0.8), (Flagellum, 2.7), (Plastid, 1.6), (Ocellus, -1.1)],
        genes: [41, 42, 36, 33, 70, 50, 9, 62, 38, 24, 65, 20, 61, 51, 0, 45, 40, 43],
    },
    Build {
        name: "Duelist",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Reflexor, 0.9), (Spike, 0.5), (Armor, -1.1), (Flagellum, 2.7), (Ocellus, -0.6)],
        genes: [31, 6, 49, 38, 41, 52, 44, 32, 12, 49, 72, 31, 49, 65, 29, 71, 51, 47],
    },
    Build {
        name: "Whirlpool",
        plan: &[(Mandible, 0.4), (Flagellum, PI), (Vacuole, 0.0), (Reflexor, -0.9), (Flagellum, 2.7), (Mandible, -0.4), (Armor, 1.9)],
        genes: [15, 33, 44, 32, 34, 43, 31, 50, 41, 43, 46, 20, 73, 50, 41, 26, 36, 58],
    },
    Build {
        name: "Monsoon",
        plan: &[(Mandible, 0.4), (Flagellum, PI), (Toxin, 1.9), (Vacuole, 0.0), (Flagellum, 2.7), (Toxin, -1.9), (Reflexor, -0.9)],
        genes: [90, 46, 0, 42, 18, 26, 53, 51, 25, 42, 28, 20, 57, 72, 29, 51, 42, 17],
    },
    Build {
        name: "Hot rod",
        plan: &[(Spike, 0.0), (Flagellum, PI), (Flagellum, 2.7), (Flagellum, -2.7), (Flagellum, 2.2), (Spike, 0.5), (Plastid, -1.3)],
        genes: [39, 6, 30, 33, 20, 29, 30, 39, 22, 27, 39, 42, 49, 62, 26, 34, 42, 33],
    },
    Build {
        name: "Vampire",
        plan: &[(Mandible, 0.0), (Flagellum, PI), (Sucker, 0.5), (Sucker, -0.5), (Plastid, 1.4), (Reflexor, -1.0), (Armor, PI - 0.7)],
        genes: [46, 0, 32, 90, 46, 26, 12, 35, 25, 90, 47, 22, 59, 78, 16, 55, 69, 36],
    },
    Build {
        name: "Battering ram",
        plan: &[(Spike, 0.4), (Flagellum, 2.7), (Armor, 0.0), (Jet, PI), (Flagellum, -2.7), (Spike, -0.4), (Plastid, FRAC_PI_2)],
        genes: [24, 12, 28, 27, 41, 35, 41, 43, 12, 62, 19, 18, 49, 56, 31, 33, 32, 64],
    },
    Build {
        name: "Pugilist",
        plan: &[(Mandible, 0.0), (Flagellum, PI), (Limb, 0.7), (Flagellum, 2.7), (Spike, -0.5), (Mandible, -0.9), (Armor, 1.7), (Plastid, -1.8)],
        genes: [50, 11, 48, 3, 33, 28, 23, 26, 21, 37, 39, 12, 27, 39, 55, 23, 56, 43],
    },
    Build {
        name: "Hedgehog",
        plan: &[(Spike, 0.0), (Armor, 1.4), (Flagellum, PI), (Spike, 0.75), (Armor, -1.4), (Spike, -0.75), (Plastid, 2.4)],
        genes: [27, 17, 42, 26, 15, 61, 25, 53, 42, 37, 55, 7, 55, 59, 39, 55, 55, 38],
    },
    Build {
        name: "Tesla hand",
        plan: &[(Spike, -0.5), (Flagellum, PI), (Shock, 0.3), (Limb, 0.3), (Flagellum, 2.7), (Plastid, -1.4), (Armor, 1.7)],
        genes: [49, 30, 27, 0, 42, 37, 16, 51, 28, 90, 65, 12, 62, 55, 73, 26, 33, 38],
    },
];
