//! `PATCH /api/dashboard/guilds/{guild_id}/economy/config`: the settings of the
//! economy and of the game (`guild::economy::settings_changes::change`).
//! `clanPointsFromRpg` is a column of the server. What the settings need of
//! those in place is judged by the handler. The refusals are the bot's, in the
//! language of the server: the handler validates the form inside `with_lang`.
use std::ops::RangeInclusive;

use runique::prelude::*;

use crate::{
    entities::economy_config,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const ANNOUNCES: [&str; 3] = ["NONE", "CHANNEL", "CHANNEL_ROLE"];
const REWARD: RangeInclusive<i32> = 1..=1_000_000;
const RAID_HEALTH: RangeInclusive<i32> = 500..=2_000_000_000;
const RAID_REWARD: RangeInclusive<i32> = 0..=1_000_000;
const DISCOUNT: RangeInclusive<i32> = 1..=90;

/// The words of the bot, and how it refuses any other.
const CHOICES: [(&str, &[&str], &str); 4] = [
    (
        "black_market_announce",
        &ANNOUNCES,
        "bot.x5_econcfg_bm_announce_invalid",
    ),
    (
        "raid_announce",
        &ANNOUNCES,
        "bot.x5_econcfg_raid_announce_invalid",
    ),
    (
        "raid_team_mode",
        &["CLAN", "RPG_GUILD"],
        "bot.x5_econcfg_raid_team_invalid",
    ),
    (
        "first_kill_announce",
        &["NONE", "BOSSES", "ALL"],
        "bot.x5_econcfg_firstkill_announce_invalid",
    ),
];
/// Numbers brought back within their limits.
const LIMITED: [(&str, RangeInclusive<i32>); 32] = [
    ("daily_reward_min", REWARD),
    ("daily_reward_max", REWARD),
    ("daily_cooldown_hour", 1..=168),
    ("work_reward_min", REWARD),
    ("work_reward_max", REWARD),
    ("work_level_bonus", 0..=10_000),
    ("work_cooldown_min", 1..=1_440),
    ("work_xp_reward", 0..=100_000),
    ("fight_cooldown_sec", 0..=3_600),
    ("boss_cooldown_min", 0..=1_440),
    ("hunt_energy_percent", 100..=500),
    ("hunt_cooldown_percent", 100..=1_000),
    ("marketplace_tax_percent", 0..=50),
    ("black_market_interval_days", 1..=365),
    ("black_market_duration_min", 15..=1_440),
    ("black_market_offer_count", 1..=25),
    ("black_market_max_quantity", 1..=99),
    ("black_market_discount_min", DISCOUNT),
    ("black_market_discount_max", DISCOUNT),
    ("raid_health_per_member", 100..=10_000_000),
    ("raid_health_floor", RAID_HEALTH),
    ("raid_health_cap", RAID_HEALTH),
    ("raid_assaults_per_member", 1..=20),
    ("raid_bought_assaults_max", 0..=20),
    ("raid_consolation_share", 0..=100),
    ("raid_energy_cost", 0..=100),
    ("raid_weekday", 0..=6),
    ("raid_hour", 0..=23),
    ("raid_duration_hours", 1..=168),
    ("raid_xp_reward", RAID_REWARD),
    ("raid_coin_reward", RAID_REWARD),
    ("raid_clan_points", 0..=100_000),
];

#[form(
    schema = economy_config,
    fields = [
        black_market_announce, raid_announce, raid_team_mode, first_kill_announce, raid_enabled,
        guilds_enabled, enabled, rpg_enabled, shop_enabled, currency_name, currency_emoji,
        currency_icon, daily_reward_min, daily_reward_max, daily_cooldown_hour, work_reward_min,
        work_reward_max, work_level_bonus, work_cooldown_min, work_xp_reward,
        adventure_cooldown_min, fight_cooldown_sec, boss_cooldown_min, hunt_energy_percent,
        hunt_cooldown_percent, first_kill_channel_id, max_energy, energy_recovery_per_hour,
        max_bet_amount, max_daily_bets, max_transfer_amount, transfer_cooldown_min,
        marketplace_tax_percent, black_market_enabled, black_market_interval_days,
        black_market_duration_min, black_market_offer_count, black_market_max_quantity,
        black_market_discount_min, black_market_discount_max, black_market_channel_id,
        black_market_role_id, raid_auto_schedule, raid_boss_name, raid_health_per_member,
        raid_health_floor, raid_health_cap, raid_assaults_per_member, raid_bought_assaults_max,
        raid_consolation_share, raid_energy_cost, raid_weekday, raid_hour, raid_duration_hours,
        raid_xp_reward, raid_coin_reward, raid_clan_points, raid_channel_id, raid_role_id
    ]
)]
pub struct GameSettings;

impl GameSettings {
    pub const NAME: &'static str = "config";
}

#[async_trait]
impl RuniqueForm for GameSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, these stay as they are.
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, known, why)) = CHOICES.iter().find(|(choice, ..)| *choice == name) {
            let sent = self.form.fields()[name].value();
            return sent.is_empty() || known.contains(&sent) || refuse(self.forms_mut(), name, why);
        }
        if let Some((_, limits)) = LIMITED.iter().find(|(number, _)| *number == name)
            && let Some(number) = self.cleaned::<i32>(name)
        {
            let number = number.clamp(*limits.start(), *limits.end());
            self.add_value(name, &number.to_string());
        }
        true
    }
}
