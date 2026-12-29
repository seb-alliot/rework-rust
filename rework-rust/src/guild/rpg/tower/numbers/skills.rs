//! The skills of the game brought into the Tower. They are made for fights
//! apart from each other: untouched, they would crush a climb where fights
//! follow one another without any rest.
use serde::{Deserialize, Serialize};

use crate::{
    chance::js_numbers::{rounded, rounded_i32},
    fighters::{
        classes::{Skill, SkillEffect},
        learnt_skills::tier_of,
    },
};

/// A skill frozen at the start: a change of class doesn't touch the climb.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerSkill {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub cooldown_turns: i32,
    pub effect: SkillEffect,
    /// How high it stands in the tree, from 1 to 4: it sets its price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<i32>,
}

impl TowerSkill {
    /// Half of the bonus of the damage is kept, the heals have a ceiling, and
    /// the wait is one turn longer.
    pub fn of(skill: &Skill) -> Self {
        let cents = |number: f64| rounded(number * 100.0) / 100.0;
        let effect = &skill.effect;
        // A share of nothing is nothing.
        let share = |share: Option<f64>, times: f64, most: f64| {
            let share = share.filter(|share| *share > 0.0);
            share.map(|share| cents(most.min(share * times)))
        };
        let damage = effect.damage_multiplier;
        Self {
            id: skill.id.to_string(),
            name: skill.name.to_string(),
            emoji: skill.emoji.to_string(),
            cooldown_turns: Ord::max(3, skill.cooldown_turns + 1),
            effect: SkillEffect {
                damage_multiplier: if damage > 0.0 {
                    cents(1.0 + (damage - 1.0) * 0.5)
                } else {
                    0.0
                },
                armor_piercing: share(effect.armor_piercing, 0.6, f64::INFINITY),
                lifesteal: share(effect.lifesteal, 0.35, 0.15),
                defense_multiplier: effect.defense_multiplier.map(|times| times.min(1.5)),
                evade_next_attack: effect.evade_next_attack,
                heal_percent: share(effect.heal_percent, 0.5, 0.12),
            },
            tier: Some(tier_of(skill)),
        }
    }

    /// What it costs for one climb: a skill from the top of the tree costs
    /// three times the first ones.
    pub fn price(&self, plain_price: i32) -> i32 {
        let times = match self.tier {
            Some(2) => 1.5,
            Some(3) => 2.0,
            Some(4) => 3.0,
            _ => 1.0,
        };
        rounded_i32(f64::from(plain_price) * times)
    }
}
