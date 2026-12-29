//! The skills given by the skill tree (`rpgSkillTree.ts`). Its other nodes add
//! to the numbers of a character: they belong to the commands of the bot.
use super::classes::{Skill, SkillEffect};

/// A node of the tree that teaches a skill, and how high it stands in it.
pub struct TeachingNode {
    pub id: &'static str,
    pub class_id: &'static str,
    pub tier: i32,
    pub skill: Skill,
}

/// By class, in the order the tree shows its branches.
pub static TEACHING_NODES: [TeachingNode; 6] = [
    TeachingNode {
        id: "war_fury_3",
        class_id: "WARRIOR",
        tier: 3,
        skill: Skill {
            id: "war_rampage",
            name: "Déchaînement",
            emoji: "💢",
            description: "Une rafale à 280 % de dégâts qui ignore un tiers de la défense adverse.",
            level_required: 17,
            cooldown_turns: 4,
            effect: SkillEffect {
                armor_piercing: Some(0.33),
                ..SkillEffect::strike(2.8)
            },
        },
    },
    TeachingNode {
        id: "war_veteran_2",
        class_id: "WARRIOR",
        tier: 3,
        skill: Skill {
            id: "war_second_wind",
            name: "Second souffle",
            emoji: "🩹",
            description: "Rend 30 % de vos PV maximum et double votre défense au tour suivant.",
            level_required: 16,
            cooldown_turns: 5,
            effect: SkillEffect {
                heal_percent: Some(0.3),
                defense_multiplier: Some(2.0),
                ..SkillEffect::strike(0.0)
            },
        },
    },
    TeachingNode {
        id: "rng_shadow_3",
        class_id: "RANGER",
        tier: 4,
        skill: Skill {
            id: "rng_shadow_strike",
            name: "Frappe de l'ombre",
            emoji: "🌑",
            description: "Frappe à 240 % et vous rend un tiers des dégâts en PV.",
            level_required: 22,
            cooldown_turns: 5,
            effect: SkillEffect {
                lifesteal: Some(0.33),
                ..SkillEffect::strike(2.4)
            },
        },
    },
    TeachingNode {
        id: "rng_precision_3",
        class_id: "RANGER",
        tier: 3,
        skill: Skill {
            id: "rng_piercing_volley",
            name: "Tir de rupture",
            emoji: "🏹",
            description: "Ignore toute la défense adverse et frappe à 200 %.",
            level_required: 17,
            cooldown_turns: 4,
            effect: SkillEffect {
                armor_piercing: Some(1.0),
                ..SkillEffect::strike(2.0)
            },
        },
    },
    TeachingNode {
        id: "mag_arcane_3",
        class_id: "MAGE",
        tier: 4,
        skill: Skill {
            id: "mag_meteor",
            name: "Météore",
            emoji: "☄️",
            description: "Une déflagration à 320 % de dégâts.",
            level_required: 22,
            cooldown_turns: 5,
            effect: SkillEffect::strike(3.2),
        },
    },
    TeachingNode {
        id: "mag_blood_3",
        class_id: "MAGE",
        tier: 4,
        skill: Skill {
            id: "mag_hemorrhage",
            name: "Hémorragie",
            emoji: "🫀",
            description: "Inflige 200 % de dégâts et vous rend 70 % du total en PV.",
            level_required: 23,
            cooldown_turns: 5,
            effect: SkillEffect {
                lifesteal: Some(0.7),
                ..SkillEffect::strike(2.0)
            },
        },
    },
];

/// How high a skill stands: its place in the tree, or 1 then 2 for the skills
/// of a class.
pub fn tier_of(skill: &Skill) -> i32 {
    const SECOND_SKILL_LEVEL: i32 = 12;
    let node = TEACHING_NODES.iter().find(|node| node.skill.id == skill.id);
    match node {
        Some(node) => node.tier,
        None if skill.level_required >= SECOND_SKILL_LEVEL => 2,
        None => 1,
    }
}
