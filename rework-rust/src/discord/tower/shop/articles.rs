//! An article of the shop beside its button, which tells its price.
use base_discord::requests::messages::components::Style;
use discord_game_screens::{GameText, Seat};
use guild_economy::{
    formulaires::towers::tower_settings::Upgrade,
    tower::{
        purchases::{Article, OnSale},
        settings::TowerRules,
    },
};

use super::{BUY, UPGRADE, contents::RewardTexts};
use crate::home::{look::TowerLook, sheet::Sheet};

/// Who buys, and with what.
pub(super) struct Counter<'a> {
    seat: &'a Seat<'a>,
    rules: &'a TowerRules<'a>,
    shards: i32,
    /// The page to come back to.
    page: String,
    /// The emoji of the currency, fit for a button.
    shard: String,
}

fn upgrade_looks(effect: &str) -> (&'static str, &'static str) {
    match effect {
        "POTION" => ("rpgPotion", "potion"),
        "HEALTH" => ("rpgHp", "health"),
        "ATTACK" => ("rpgAtk", "attack"),
        "DEFENSE" => ("rpgDef", "defense"),
        "SPEED" => ("rpgSpd", "speed"),
        "CRIT" => ("rpgCrit", "crit"),
        "FORTUNE" => ("rpgChest", "fortune"),
        _ => ("coins", "gold"),
    }
}

/// The name a server chose, or the usual one of what it does.
pub(super) fn upgrade_name(seat: &Seat<'_>, upgrade: &Upgrade) -> String {
    if upgrade.name.is_empty() {
        let (_, effect) = upgrade_looks(upgrade.effect);
        seat.said(&format!("tower_upgrade_name_{effect}"))
    } else {
        upgrade.name.clone()
    }
}

impl<'a> Counter<'a> {
    pub(super) fn of(
        seat: &'a Seat<'a>,
        rules: &'a TowerRules<'a>,
        shards: i32,
        page: usize,
    ) -> Self {
        // A text that isn't an emoji would have the whole message refused.
        let is_emoji = rules.currency_emoji.as_emoji().is_some();
        Self {
            seat,
            rules,
            shards,
            page: page.to_string(),
            shard: if is_emoji {
                rules.currency_emoji.to_string()
            } else {
                seat.icon("rpgShard")
            },
        }
    }

    pub(super) fn upgrade(&self, sold: &OnSale, sheet: &mut Sheet) {
        let (seat, upgrade) = (self.seat, &sold.upgrade);
        let (icon, effect) = upgrade_looks(upgrade.effect);
        let icon = seat.icon_or(&upgrade.emoji, icon);
        let (level, most) = (sold.level, upgrade.max_level);
        let text = format!("tower_upgrade_effect_{effect}");
        let effect = seat.told(&text, &[("value", &upgrade.per_level)]);
        let effect = seat.told("tower_upgrade_per_level", &[("effect", &effect)]);
        let name = upgrade_name(seat, upgrade);
        let mut text = format!("{icon} **{name}** ({level}/{most})\n-# {effect}");
        if !upgrade.description.is_empty() {
            text.push_str(&format!("\n-# {}", upgrade.description));
        }
        let is_maxed = level >= most;
        let price = sold.price.to_string();
        let maxed = seat.said("tower_shop_maxed");
        let looks = if is_maxed {
            ("", maxed.as_str())
        } else {
            (self.shard.as_str(), price.as_str())
        };
        let rest = [upgrade.id.as_str(), self.page.as_str()];
        let button = seat.labelled(Style::Success, looks, UPGRADE, &rest);
        let is_refused = is_maxed || f64::from(self.shards) < sold.price;
        sheet.section(&text, button.disabled(is_refused));
    }

    pub(super) fn article(&self, article: &Article, sheet: &mut Sheet) {
        let (seat, reward) = (self.seat, &article.sold.reward);
        let most = reward.max_purchases;
        let is_limited = most > 0;
        let is_sold_out = is_limited && article.bought >= i64::from(most);
        let mut text = format!("{} **{}**", seat.reward_icon(&article.sold), reward.name);
        if is_limited {
            let told = match reward.limit_period.as_str() {
                "DAILY" => "tower_shop_purchases_daily",
                "WEEKLY" => "tower_shop_purchases_weekly",
                _ => "tower_shop_purchases",
            };
            let count = seat.told(told, &[("count", &article.bought), ("max", &most)]);
            text.push_str(&format!(" · {count}"));
        }
        let contents = seat.contents(&article.sold, self.rules);
        if !contents.is_empty() {
            text.push_str(&format!("\n{contents}"));
        }
        if !reward.description.is_empty() {
            text.push_str(&format!("\n-# {}", reward.description));
        }
        let is_gone = article.is_owned || is_sold_out;
        let label = if article.is_owned {
            seat.said("tower_shop_owned")
        } else if is_sold_out {
            seat.said("tower_shop_limit")
        } else {
            reward.price.to_string()
        };
        let emoji = if is_gone { "" } else { &self.shard };
        let rest = [reward.id.as_str(), self.page.as_str()];
        let button = seat.labelled(Style::Success, (emoji, &label), BUY, &rest);
        let is_refused = is_gone || self.shards < reward.price;
        sheet.section(&text, button.disabled(is_refused));
    }
}
