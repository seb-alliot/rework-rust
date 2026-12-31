//! What a reward of the Tower holds, on a line: an article of the shop, or a milestone.
use std::fmt::Display;

use discord_game_screens::{Seat, icons::gauge_number};
use guild_economy::tower::{
    climbs::Milestone,
    prizes::{Stat, StatGain, stat_gain},
    settings::TowerRules,
};
use guild_progression::players::Playing;

use crate::home::look::TowerLook;

const RANDOM: &str = "RANDOM";
const MILESTONE: &str = "MILESTONE";

pub trait RewardTexts: TowerLook {
    /// The emoji of the coins of the server.
    fn server_coin(&self) -> String;

    fn reward_icon(&self, reward: &Milestone) -> String {
        let usual = if reward.reward.kind == MILESTONE {
            "trophy"
        } else {
            "rpgDaily"
        };
        self.icon_or(&reward.reward.emoji, usual)
    }

    /// A statistic given to the character: `+1 Attack`, `+8 max HP`.
    fn stat_gained(&self, gain: StatGain) -> String {
        let (icon, stat) = match gain.stat {
            Stat::Points => {
                let told = self.told("tower_reward_stat_points", &[("amount", &gain.amount)]);
                return format!("{} {told}", self.icon("rpgUp"));
            }
            Stat::Health => {
                let told = self.told("tower_reward_stat_health", &[("gain", &gain.amount)]);
                return format!("{} {told}", self.icon("rpgHp"));
            }
            Stat::Attack => ("rpgAtk", "rpg_stat_attack"),
            Stat::Defense => ("rpgDef", "rpg_stat_defense"),
            Stat::Speed => ("rpgSpd", "rpg_stat_speed"),
        };
        let stat = self.told(stat, &[]);
        let told = self.told(
            "tower_reward_stat",
            &[("gain", &gain.amount), ("stat", &stat)],
        );
        format!("{} {told}", self.icon(icon))
    }

    /// All that a reward pays; empty for one that pays nothing.
    fn contents(&self, reward: &Milestone, rules: &TowerRules<'_>) -> String {
        let Milestone { reward, title_name } = reward;
        let counted = |icon: &str, text: &str, name: &str, amount: &dyn Display| {
            let told = self.told(text, &[(name, amount)]);
            format!("{} {told}", self.icon(icon))
        };
        let mut parts = Vec::new();
        if reward.coins > 0 {
            parts.push(format!("{} {}", self.server_coin(), reward.coins));
        }
        if reward.xp > 0 {
            let xp = &reward.xp;
            parts.push(counted("rpgXp", "tower_reward_xp", "amount", xp));
        }
        if reward.max_energy > 0 {
            let most = gauge_number(reward.max_energy.into());
            parts.push(counted(
                "rpgEnergy",
                "tower_reward_max_energy",
                "amount",
                &most,
            ));
        }
        if reward.reclass_vouchers > 0 {
            parts.push(counted(
                "rpgCharacter",
                "tower_reward_reclass_vouchers",
                "count",
                &reward.reclass_vouchers,
            ));
        }
        if reward.stat.as_deref() == Some(RANDOM) {
            // Drawn when it is paid.
            parts.push(counted(
                "rpgUp",
                "tower_reward_stat_random",
                "amount",
                &reward.stat_amount,
            ));
        } else {
            let gain = stat_gain(reward.stat.as_deref(), reward.stat_amount, 0.0);
            parts.extend(gain.map(|gain| self.stat_gained(gain)));
        }
        if reward.clan_points > 0 {
            parts.push(counted(
                "rpgClan",
                "tower_reward_clan_points",
                "amount",
                &reward.clan_points,
            ));
        }
        if let Some(item) = written(reward.item_name.as_deref()) {
            parts.push(format!("{} {item}", self.icon("rpgBag")));
        }
        if let Some(title) = written(title_name.as_deref()) {
            parts.push(counted("star", "tower_reward_title", "name", &title));
        }
        if let Some(role_id) = written(reward.role_id.as_deref()) {
            parts.push(format!("<@&{role_id}>"));
        }
        if reward.shards > 0 {
            parts.push(format!("{} {}", self.shard(rules), reward.shards));
        }
        parts.join(" · ")
    }
}

/// `None` for what a server left empty.
fn written(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

impl RewardTexts for Seat<'_> {
    fn server_coin(&self) -> String {
        self.icon_or(&self.settings().currency_emoji, "coins")
    }
}
