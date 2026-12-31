//! The nodes of the skill tree that add to the numbers of a character
//! (`rpgSkillTree.ts`). Those that teach a skill are with the fighters.
use super::bonuses::Bonuses;

struct Node {
    id: &'static str,
    most_rank: i32,
    /// For one rank.
    bonuses: Bonuses,
}

static NODES: [Node; 22] = [
    Node {
        id: "war_bulwark_1",
        most_rank: 3,
        bonuses: Bonuses {
            defense: 4.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_bulwark_2",
        most_rank: 3,
        bonuses: Bonuses {
            max_health: 25.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_bulwark_3",
        most_rank: 2,
        bonuses: Bonuses {
            damage_reduction: 0.04,
            defense_share: 0.05,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_bulwark_4",
        most_rank: 1,
        bonuses: Bonuses {
            thorns: 0.12,
            defense: 10.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_fury_1",
        most_rank: 3,
        bonuses: Bonuses {
            attack: 4.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_fury_2",
        most_rank: 2,
        bonuses: Bonuses {
            armor_piercing: 0.06,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_veteran_1",
        most_rank: 3,
        bonuses: Bonuses {
            max_health_share: 0.03,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "war_veteran_3",
        most_rank: 2,
        bonuses: Bonuses {
            lifesteal: 0.05,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_precision_1",
        most_rank: 3,
        bonuses: Bonuses {
            critical_chance: 0.02,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_precision_2",
        most_rank: 2,
        bonuses: Bonuses {
            armor_piercing: 0.07,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_shadow_1",
        most_rank: 3,
        bonuses: Bonuses {
            speed: 4.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_shadow_2",
        most_rank: 2,
        bonuses: Bonuses {
            damage_reduction: 0.04,
            speed_share: 0.04,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_tracker_1",
        most_rank: 3,
        bonuses: Bonuses {
            max_health: 18.0,
            speed: 2.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_tracker_2",
        most_rank: 2,
        bonuses: Bonuses {
            critical_chance: 0.03,
            attack_share: 0.04,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "rng_tracker_3",
        most_rank: 1,
        bonuses: Bonuses {
            critical_chance: 0.06,
            armor_piercing: 0.08,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_arcane_1",
        most_rank: 3,
        bonuses: Bonuses {
            attack: 5.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_arcane_2",
        most_rank: 2,
        bonuses: Bonuses {
            armor_piercing: 0.08,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_blood_1",
        most_rank: 3,
        bonuses: Bonuses {
            lifesteal: 0.03,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_blood_2",
        most_rank: 2,
        bonuses: Bonuses {
            lifesteal: 0.05,
            attack_share: 0.04,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_ward_1",
        most_rank: 3,
        bonuses: Bonuses {
            defense: 3.0,
            max_health: 15.0,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_ward_2",
        most_rank: 2,
        bonuses: Bonuses {
            damage_reduction: 0.05,
            ..Bonuses::NONE
        },
    },
    Node {
        id: "mag_ward_3",
        most_rank: 1,
        bonuses: Bonuses {
            thorns: 0.15,
            defense_share: 0.08,
            ..Bonuses::NONE
        },
    },
];

/// How many times a node may be bought. Those that teach a skill are bought once.
pub fn most_rank(id: &str) -> i32 {
    let node = NODES.iter().find(|node| node.id == id);
    node.map_or(1, |node| node.most_rank)
}

/// Everything the nodes bought give, each with its rank. A node gone from the
/// tree gives nothing.
pub fn bonuses_of<'a>(bought: impl IntoIterator<Item = (&'a str, i32)>) -> Bonuses {
    let mut total = Bonuses::NONE;
    for (id, rank) in bought {
        if let Some(node) = NODES.iter().find(|node| node.id == id) {
            let rank = Ord::clamp(rank, 0, node.most_rank);
            total.add(&node.bonuses, f64::from(rank));
        }
    }
    total
}
