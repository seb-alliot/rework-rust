//! The spells the game offers for the bosses of its raids.
use runique::prelude::Serialize;

use Number::{Decimal, Whole};

/// A number as JavaScript writes it: a whole one without decimals.
#[derive(Clone, Copy, Serialize)]
#[serde(untagged)]
pub(crate) enum Number {
    Whole(i64),
    Decimal(f64),
}

impl From<f64> for Number {
    fn from(number: f64) -> Self {
        if number.fract() == 0.0 {
            Whole(number as i64)
        } else {
            Decimal(number)
        }
    }
}

/// A spell of a boss. What the game leaves out of one stays out of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RaidSpell<T> {
    pub id: T,
    pub name: T,
    pub emoji: T,
    pub icon: T,
    pub description: T,
    pub cooldown_turns: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger_below_health: Option<Number>,
    pub effect: SpellEffect,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SpellEffect {
    pub damage_multiplier: Number,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub armor_piercing: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifesteal: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_reduction: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thorns: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defense_multiplier: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stun_next_turn: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_turns: Option<i32>,
}

const NO_EFFECT: SpellEffect = SpellEffect {
    damage_multiplier: Whole(0),
    armor_piercing: None,
    lifesteal: None,
    damage_reduction: None,
    thorns: None,
    defense_multiplier: None,
    stun_next_turn: None,
    duration_turns: None,
};

/// The spells a boss may be given (`RAID_SPELLS` of `rpgRaidContent.ts`).
pub(crate) static SPELLS: [RaidSpell<&str>; 8] = [
    RaidSpell {
        id: "crushing_blow",
        name: "Frappe écrasante",
        emoji: "💥",
        icon: "AlertTriangle",
        description: "Un coup massif à 190 % de dégâts.",
        cooldown_turns: 3,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Decimal(1.9),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "armor_breaker",
        name: "Brise-armure",
        emoji: "🪓",
        icon: "Unlock",
        description: "Ignore 60 % de votre défense.",
        cooldown_turns: 4,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Decimal(1.4),
            armor_piercing: Some(Decimal(0.6)),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "devouring_maw",
        name: "Gueule dévorante",
        emoji: "🩸",
        icon: "Heart",
        description: "Rend au boss la moitié des dégâts infligés.",
        cooldown_turns: 5,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Decimal(1.2),
            lifesteal: Some(Decimal(0.5)),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "stone_carapace",
        name: "Carapace de pierre",
        emoji: "🪨",
        icon: "Pillar",
        description: "Le boss ne frappe pas et triple sa défense pendant deux tours.",
        cooldown_turns: 5,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Whole(0),
            defense_multiplier: Some(Whole(3)),
            duration_turns: Some(2),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "terrifying_roar",
        name: "Rugissement terrifiant",
        emoji: "📢",
        icon: "Bell",
        description: "Vous perdez votre tour suivant.",
        cooldown_turns: 6,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Whole(0),
            stun_next_turn: Some(true),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "burning_scales",
        name: "Écailles brûlantes",
        emoji: "🔥",
        icon: "Sun",
        description: "Renvoie un quart des dégâts reçus pendant trois tours.",
        cooldown_turns: 6,
        trigger_below_health: None,
        effect: SpellEffect {
            damage_multiplier: Whole(0),
            thorns: Some(Decimal(0.25)),
            duration_turns: Some(3),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "frenzy",
        name: "Frénésie",
        emoji: "😤",
        icon: "Sparkles",
        description: "À mi-réserve, le boss frappe plus fort et encaisse mieux pendant trois tours.",
        cooldown_turns: 5,
        trigger_below_health: Some(Decimal(0.5)),
        effect: SpellEffect {
            damage_multiplier: Decimal(1.5),
            damage_reduction: Some(Decimal(0.3)),
            duration_turns: Some(3),
            ..NO_EFFECT
        },
    },
    RaidSpell {
        id: "last_breath",
        name: "Souffle d'agonie",
        emoji: "☄️",
        icon: "Ghost",
        description: "Sous un quart de réserve, un souffle à 260 % de dégâts.",
        cooldown_turns: 4,
        trigger_below_health: Some(Decimal(0.25)),
        effect: SpellEffect {
            damage_multiplier: Decimal(2.6),
            armor_piercing: Some(Decimal(0.3)),
            ..NO_EFFECT
        },
    },
];
