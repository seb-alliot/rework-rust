//! A reward: what it is worth, and what limits it.
use runique::prelude::*;

use super::{
    MILESTONES, SHOP,
    form::{PERIODS, STATS},
};
use crate::{
    Known,
    prizes::{Fact, Names, Prize},
    titles::Title,
};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

/// What a point of vitality is worth.
const HEALTH_PER_POINT: i64 = 8;

pub(super) const NAMES: Names = Names {
    coins: "coins",
    xp: "xp",
    item: "itemName",
    title: "titleId",
    role: "roleId",
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Shop,
    Milestone,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    pub(super) id: String,
    pub kind: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) description: String,
    #[serde(default)]
    pub(super) emoji: String,
    pub(super) price: i64,
    pub(super) floor: i64,
    pub(super) repeatable: bool,
    title_id: Option<String>,
    role_id: Option<String>,
    coins: i64,
    xp: i64,
    pub(super) clan_points: i64,
    item_name: Option<String>,
    pub(super) shards: i64,
    pub(super) stat: Option<String>,
    #[serde(default)]
    pub(super) stat_amount: i64,
    #[serde(default)]
    pub(super) max_energy: i64,
    #[serde(default)]
    pub(super) reclass_vouchers: i64,
    /// `0`: as many as they like.
    #[serde(default)]
    pub(super) max_purchases: i64,
    #[serde(default)]
    pub(super) limit_period: String,
    pub(super) enabled: bool,
}

impl Kind {
    /// As the bot names it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Shop => "SHOP",
            Self::Milestone => "MILESTONE",
        }
    }

    pub(super) fn part(self) -> &'static str {
        match self {
            Self::Shop => SHOP,
            Self::Milestone => MILESTONES,
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Self::Shop => "shopping-cart",
            Self::Milestone => "bookmark",
        }
    }
}

impl Reward {
    pub(super) fn new(kind: Kind) -> Self {
        Self {
            id: String::new(),
            kind: kind.id().to_owned(),
            name: String::new(),
            description: String::new(),
            emoji: String::new(),
            price: 100,
            floor: 10,
            repeatable: false,
            title_id: None,
            role_id: None,
            coins: 0,
            xp: 0,
            clan_points: 0,
            item_name: None,
            shards: 0,
            stat: None,
            stat_amount: 1,
            max_energy: 0,
            reclass_vouchers: 0,
            max_purchases: 0,
            limit_period: PERIODS[0].0.to_owned(),
            enabled: true,
        }
    }

    pub(super) fn prize(&self) -> Prize {
        Prize {
            coins: self.coins,
            xp: self.xp,
            item: self.item_name.clone(),
            title: self.title_id.clone(),
            role: self.role_id.clone(),
        }
    }

    fn stat_label(&self) -> Option<String> {
        let stat = self.stat.as_deref()?;
        let (id, name) = STATS.into_iter().find(|(id, _)| *id == stat)?;
        let worth = if id == "HEALTH" { HEALTH_PER_POINT } else { 1 };
        let amount = number(self.stat_amount * worth);
        Some(match id {
            "POINTS" => text_with("eco_tower_reward_stat_points", &[("amount", &amount)]),
            "RANDOM" => text_with("eco_tower_reward_stat_random", &[("amount", &amount)]),
            _ => text_with(
                "eco_tower_reward_stat",
                &[("amount", &amount), ("stat", &text(name))],
            ),
        })
    }

    fn limit_label(&self) -> String {
        let name = match self.limit_period.as_str() {
            "DAILY" => "eco_tower_reward_max_purchases_daily",
            "WEEKLY" => "eco_tower_reward_max_purchases_weekly",
            _ => "eco_tower_reward_max_purchases",
        };
        text_with(name, &[("max", &number(self.max_purchases))])
    }

    pub(super) fn facts(
        &self,
        currency: &str,
        titles: &[Title],
        roles: &[Choice],
        known: &Known,
    ) -> Vec<Fact> {
        let title = self.title_id.as_deref().filter(|id| !id.is_empty());
        let title = title.map(|id| {
            let saved = titles.iter().find(|title| title.id == id);
            saved.map_or(id, |title| title.name.as_str())
        });
        let xp = text("eco_dungeon_rpg_xp");
        let mut facts = self.prize().facts(&xp, title, roles, known);
        if self.clan_points > 0 {
            facts.push(Fact::of(
                "shield",
                text_with(
                    "eco_tower_reward_clan_points",
                    &[("amount", &number(self.clan_points))],
                ),
            ));
        }
        if let Some(label) = self.stat_label() {
            facts.push(Fact::of("arrow-up-right", label));
        }
        if self.max_energy > 0 {
            facts.push(Fact::of(
                "zap",
                text_with(
                    "eco_tower_reward_max_energy",
                    &[("amount", &number(self.max_energy))],
                ),
            ));
        }
        if self.reclass_vouchers > 0 {
            facts.push(Fact::of(
                "refresh-cw",
                text_with(
                    "eco_tower_reward_reclass_vouchers",
                    &[("count", &number(self.reclass_vouchers))],
                ),
            ));
        }
        if self.shards > 0 {
            facts.push(Fact::of(
                "diamond",
                format!("+{} {currency}", number(self.shards)),
            ));
        }
        if self.repeatable {
            facts.push(Fact::of("", text("eco_tower_reward_repeatable")));
        }
        if self.repeatable && self.max_purchases > 0 {
            facts.push(Fact::of("", self.limit_label()));
        }
        facts
    }
}
