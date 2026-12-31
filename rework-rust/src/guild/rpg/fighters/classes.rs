//! The classes of the game and the two skills each one learns with its levels
//! (`rpgClasses.ts`).
use serde::{Deserialize, Serialize};

/// What a skill does, for the fights to read.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillEffect {
    /// 0 for a skill that doesn't strike.
    #[serde(serialize_with = "crate::chance::js_numbers::as_js")]
    pub damage_multiplier: f64,
    /// The share of the defense that is ignored.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::chance::js_numbers::some_as_js"
    )]
    pub armor_piercing: Option<f64>,
    /// The share of the damage given back in health.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::chance::js_numbers::some_as_js"
    )]
    pub lifesteal: Option<f64>,
    /// What the defense is multiplied by until the next blow received.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::chance::js_numbers::some_as_js"
    )]
    pub defense_multiplier: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evade_next_attack: Option<bool>,
    /// The share of the full health it gives back.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::chance::js_numbers::some_as_js"
    )]
    pub heal_percent: Option<f64>,
}

impl SkillEffect {
    /// A skill that only strikes, `multiplier` times as hard.
    pub(super) const fn strike(multiplier: f64) -> Self {
        Self {
            damage_multiplier: multiplier,
            armor_piercing: None,
            lifesteal: None,
            defense_multiplier: None,
            evade_next_attack: None,
            heal_percent: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Skill {
    pub id: &'static str,
    pub name: &'static str,
    pub emoji: &'static str,
    pub description: &'static str,
    pub level_required: i32,
    pub cooldown_turns: i32,
    pub effect: SkillEffect,
}

/// What a class multiplies the numbers of a character by.
#[derive(Clone, Copy, Debug)]
pub struct Modifiers {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
}

impl Modifiers {
    /// For who has no class yet.
    pub const NONE: Self = Self {
        attack: 1.0,
        defense: 1.0,
        speed: 1.0,
        max_health: 1.0,
    };
}

/// What a class always gives, each a share from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Passive {
    pub damage_reduction: f64,
    pub critical_chance: f64,
    pub armor_piercing: f64,
}

impl Passive {
    pub const NONE: Self = Self {
        damage_reduction: 0.0,
        critical_chance: 0.0,
        armor_piercing: 0.0,
    };
}

pub struct Class {
    pub id: &'static str,
    pub name: &'static str,
    pub emoji: &'static str,
    pub description: &'static str,
    pub modifiers: Modifiers,
    pub passive_name: &'static str,
    pub passive_description: &'static str,
    pub passive: Passive,
    pub skills: [Skill; 2],
}

pub static CLASSES: [Class; 3] = [
    Class {
        id: "WARRIOR",
        name: "Guerrier",
        emoji: "🛡️",
        description: "Encaisse tout, avance quand même. Le choix sûr pour apprendre le jeu.",
        modifiers: Modifiers {
            attack: 1.0,
            defense: 1.25,
            speed: 0.9,
            max_health: 1.2,
        },
        passive_name: "Peau de fer",
        passive_description: "Réduit de 15 % tous les dégâts subis.",
        passive: Passive {
            damage_reduction: 0.15,
            ..Passive::NONE
        },
        skills: [
            Skill {
                id: "brutal_strike",
                name: "Frappe Brutale",
                emoji: "💥",
                description: "Un coup massif à 200 % de dégâts.",
                level_required: 5,
                cooldown_turns: 3,
                effect: SkillEffect::strike(2.0),
            },
            Skill {
                id: "war_cry",
                name: "Cri de Guerre",
                emoji: "📢",
                description: "Double votre défense pour le tour suivant et rend 10 % de vos PV.",
                level_required: 12,
                cooldown_turns: 4,
                effect: SkillEffect {
                    defense_multiplier: Some(2.0),
                    heal_percent: Some(0.1),
                    ..SkillEffect::strike(0.0)
                },
            },
        ],
    },
    Class {
        id: "RANGER",
        name: "Rôdeur",
        emoji: "🏹",
        description: "Frappe vite et souvent, esquive le reste. Récompense les bons timings.",
        modifiers: Modifiers {
            attack: 1.1,
            defense: 0.9,
            speed: 1.35,
            max_health: 0.95,
        },
        passive_name: "Œil de lynx",
        passive_description: "Ajoute 12 % de chances de coup critique.",
        passive: Passive {
            critical_chance: 0.12,
            ..Passive::NONE
        },
        skills: [
            Skill {
                id: "precise_shot",
                name: "Tir Précis",
                emoji: "🎯",
                description: "Ignore intégralement la défense adverse.",
                level_required: 5,
                cooldown_turns: 3,
                effect: SkillEffect {
                    armor_piercing: Some(1.0),
                    ..SkillEffect::strike(1.3)
                },
            },
            Skill {
                id: "evasion",
                name: "Esquive",
                emoji: "🌀",
                description: "Évite totalement la prochaine attaque ennemie.",
                level_required: 12,
                cooldown_turns: 4,
                effect: SkillEffect {
                    evade_next_attack: Some(true),
                    ..SkillEffect::strike(0.0)
                },
            },
        ],
    },
    Class {
        id: "MAGE",
        name: "Mage",
        emoji: "🔮",
        description: "Fragile mais dévastateur. Les armures ne le ralentissent pas.",
        modifiers: Modifiers {
            attack: 1.35,
            defense: 0.8,
            speed: 1.0,
            max_health: 0.85,
        },
        passive_name: "Percée arcanique",
        passive_description: "Vos attaques ignorent 30 % de la défense adverse.",
        passive: Passive {
            armor_piercing: 0.3,
            ..Passive::NONE
        },
        skills: [
            Skill {
                id: "fireball",
                name: "Boule de Feu",
                emoji: "🔥",
                description: "Une déflagration à 230 % de dégâts.",
                level_required: 5,
                cooldown_turns: 3,
                effect: SkillEffect::strike(2.3),
            },
            Skill {
                id: "life_drain",
                name: "Drain de Vie",
                emoji: "🩸",
                description: "Inflige 150 % de dégâts et vous rend la moitié en PV.",
                level_required: 12,
                cooldown_turns: 4,
                effect: SkillEffect {
                    lifesteal: Some(0.5),
                    ..SkillEffect::strike(1.5)
                },
            },
        ],
    },
];

/// The class kept under `id`, `None` before it is chosen.
pub fn class(id: Option<&str>) -> Option<&'static Class> {
    CLASSES.iter().find(|class| Some(class.id) == id)
}

/// The skills of a class someone of this level may use.
pub fn skills_at(class_id: Option<&str>, level: i32) -> impl Iterator<Item = &'static Skill> {
    let skills = class(class_id).map(|class| class.skills.iter());
    let skills = skills.into_iter().flatten();
    skills.filter(move |skill| level >= skill.level_required)
}
