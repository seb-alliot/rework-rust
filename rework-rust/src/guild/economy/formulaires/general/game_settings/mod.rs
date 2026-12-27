//! The settings of the economy and of the game, a part of them at a time: the currency
//! (`/economy/settings/save`), the black market (`/economy/blackmarket/save`), the raid
//! (`/rpg/raid/save`), what the game gives the clans (`/rpg/clan-bridge/save`) and the
//! rules of the game (`/rpg/rules/save`). They all go to
//! `PATCH /api/dashboard/guilds/{guild_id}/economy/config`
//! (`guild::economy::settings_changes::change`), where what isn't sent stays as it is.
mod sent_values;

use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use base_database::db::set_if_present;
use base_web::response::Failure;
use entities_games::economy_config::{self, ActiveModel, Model};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Picture, SeveralIfShown, ToggleIfShown, Words},
    describe,
};
use sent_values::{Fields, check, columns, reward_range};

const ANNOUNCES: [&str; 3] = ["NONE", "CHANNEL", "CHANNEL_ROLE"];

/// How the players of a raid may be gathered, the usual way first.
pub const TEAM_MODES: [&str; 2] = ["CLAN", "RPG_GUILD"];

const FIRST_KILL_ANNOUNCES: [&str; 3] = ["NONE", "BOSSES", "ALL"];

const REWARD: RangeInclusive<i32> = 1..=1_000_000;

#[form(
    schema = economy_config,
    fields = [
        rpg_enabled, shop_enabled, guilds_enabled, currency_name, currency_emoji, currency_icon,
        adventure_cooldown_min, max_energy, energy_recovery_per_hour, daily_reward_min,
        daily_reward_max, daily_cooldown_hour, work_reward_min, work_reward_max, work_level_bonus,
        work_xp_reward, work_cooldown_min, max_bet_amount, max_daily_bets, max_transfer_amount,
        transfer_cooldown_min, marketplace_tax_percent, fight_cooldown_sec, boss_cooldown_min,
        hunt_energy_percent, hunt_cooldown_percent, first_kill_announce, first_kill_channel_id,
        black_market_enabled, black_market_interval_days, black_market_duration_min,
        black_market_offer_count, black_market_max_quantity, black_market_discount_min,
        black_market_discount_max, black_market_announce, black_market_channel_id,
        black_market_role_id, raid_enabled, raid_team_mode, raid_auto_schedule, raid_weekday,
        raid_hour, raid_duration_hours, raid_boss_name, raid_health_per_member,
        raid_assaults_per_member, raid_bought_assaults_max, raid_health_floor, raid_health_cap,
        raid_energy_cost, raid_xp_reward, raid_coin_reward, raid_clan_points,
        raid_consolation_share, raid_announce, raid_channel_id, raid_role_id, arena_enabled,
        campaign_enabled, village_enabled, arena_min_level, arena_energy_cost, arena_cooldown_min,
        reclass_cost, respec_cost, disenchant_cost, class_unlock_level, stat_points_per_level,
        daily_streak_early_step_pct, daily_streak_early_days, daily_streak_late_step_pct,
        daily_streak_max_bonus_pct, first_win_bonus_pct, dungeon_idle_timeout_min,
        dungeons_per_guild_max, raid_equal_share_pct, fish_weight_common, fish_weight_uncommon,
        fish_weight_rare, fish_weight_epic, fish_weight_legendary, campaign_reward_pct,
        campaign_target_pct, guild_building_cost_pct, guild_shop_discount_cap_pct,
        guild_forge_success_cap_pct, guild_xp_bonus_cap_pct, guild_coin_bonus_cap_pct
    ]
)]
pub struct GameSettings;

impl PageForm for GameSettings {
    const NAME: &'static str = "game_settings";
    /// The channels of the game and its gambling games have routes of their own, and
    /// `clanPointsFromRpg` is a column of the server.
    const FIELDS: &'static [Field] = &[
        ("rpgEnabled", ToggleIfShown),
        ("shopEnabled", ToggleIfShown),
        ("guildsEnabled", ToggleIfShown),
        ("channelIds", SeveralIfShown),
        ("currencyName", Words),
        ("currencyEmoji", Words),
        ("currencyIcon", Picture),
        ("adventureCooldownMin", Number),
        ("maxEnergy", Number),
        ("energyRecoveryPerHour", Number),
        ("dailyRewardMin", Number),
        ("dailyRewardMax", Number),
        ("dailyCooldownHour", Number),
        ("workRewardMin", Number),
        ("workRewardMax", Number),
        ("workLevelBonus", Number),
        ("workXpReward", Number),
        ("workCooldownMin", Number),
        ("games.dice", ToggleIfShown),
        ("games.roulette", ToggleIfShown),
        ("games.rps", ToggleIfShown),
        ("games.guess", ToggleIfShown),
        ("maxBetAmount", Number),
        ("maxDailyBets", Number),
        ("maxTransferAmount", Number),
        ("transferCooldownMin", Number),
        ("marketplaceTaxPercent", Number),
        ("fightCooldownSec", Number),
        ("bossCooldownMin", Number),
        ("huntEnergyPercent", Number),
        ("huntCooldownPercent", Number),
        ("firstKillAnnounce", Words),
        ("firstKillChannelId", Words),
        ("blackMarketEnabled", ToggleIfShown),
        ("blackMarketIntervalDays", Number),
        ("blackMarketDurationMin", Number),
        ("blackMarketOfferCount", Number),
        ("blackMarketMaxQuantity", Number),
        ("blackMarketDiscountMin", Number),
        ("blackMarketDiscountMax", Number),
        ("blackMarketAnnounce", Words),
        ("blackMarketChannelId", Words),
        ("blackMarketRoleId", Words),
        ("raidEnabled", ToggleIfShown),
        ("raidTeamMode", Words),
        ("raidAutoSchedule", ToggleIfShown),
        ("raidWeekday", Number),
        ("raidHour", Number),
        ("raidDurationHours", Number),
        ("raidBossName", Words),
        ("raidHealthPerMember", Number),
        ("raidAssaultsPerMember", Number),
        ("raidBoughtAssaultsMax", Number),
        ("raidHealthFloor", Number),
        ("raidHealthCap", Number),
        ("raidEnergyCost", Number),
        ("raidXpReward", Number),
        ("raidCoinReward", Number),
        ("raidClanPoints", Number),
        ("raidConsolationShare", Number),
        ("raidAnnounce", Words),
        ("raidChannelId", Words),
        ("raidRoleId", Words),
        ("clanPointsFromRpg", ToggleIfShown),
        ("arenaEnabled", ToggleIfShown),
        ("campaignEnabled", ToggleIfShown),
        ("villageEnabled", ToggleIfShown),
        ("arenaMinLevel", Number),
        ("arenaEnergyCost", Number),
        ("arenaCooldownMin", Number),
        ("reclassCost", Number),
        ("respecCost", Number),
        ("disenchantCost", Number),
        ("classUnlockLevel", Number),
        ("statPointsPerLevel", Number),
        ("dailyStreakEarlyStepPct", Number),
        ("dailyStreakEarlyDays", Number),
        ("dailyStreakLateStepPct", Number),
        ("dailyStreakMaxBonusPct", Number),
        ("firstWinBonusPct", Number),
        ("dungeonIdleTimeoutMin", Number),
        ("dungeonsPerGuildMax", Number),
        ("raidEqualSharePct", Number),
        ("fishWeightCommon", Number),
        ("fishWeightUncommon", Number),
        ("fishWeightRare", Number),
        ("fishWeightEpic", Number),
        ("fishWeightLegendary", Number),
        ("campaignRewardPct", Number),
        ("campaignTargetPct", Number),
        ("guildBuildingCostPct", Number),
        ("guildShopDiscountCapPct", Number),
        ("guildForgeSuccessCapPct", Number),
        ("guildXpBonusCapPct", Number),
        ("guildCoinBonusCapPct", Number),
    ];
}

impl RuniqueForm for GameSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// The settings sent, once they hold together with those in place.
pub struct SentSettings {
    pub columns: ActiveModel,
    /// Whether the economy runs, which the server keeps too.
    pub is_on: Option<bool>,
    /// Whether the game gives the clans points: a column of the server.
    pub feeds_clans: Option<bool>,
}

pub enum WrongSettings {
    Said(Failure),
    /// A text of the bot, in the language of the server.
    OfBot(&'static str),
}

impl From<Failure> for WrongSettings {
    fn from(failure: Failure) -> Self {
        Self::Said(failure)
    }
}

impl GameSettings {
    /// What `sent` changes of the settings `current`.
    pub fn read(
        sent: &Value,
        current: &Model,
        are_clans_on: bool,
    ) -> Result<SentSettings, WrongSettings> {
        let sent = Fields(sent);
        check(&sent, current, are_clans_on)?.map_err(WrongSettings::OfBot)?;
        let stored = (current.daily_reward_min, current.daily_reward_max);
        let daily = reward_range(&sent, ("dailyRewardMin", "dailyRewardMax"), stored)
            .ok_or(WrongSettings::OfBot("x5_econcfg_daily_range"))?;
        let stored = (current.work_reward_min, current.work_reward_max);
        let work = reward_range(&sent, ("workRewardMin", "workRewardMax"), stored)
            .ok_or(WrongSettings::OfBot("x5_econcfg_work_range"))?;
        let columns = ActiveModel {
            daily_reward_min: set_if_present(daily.0),
            daily_reward_max: set_if_present(daily.1),
            work_reward_min: set_if_present(work.0),
            work_reward_max: set_if_present(work.1),
            ..columns(&sent)?
        };
        let is_on = sent.flag("enabled")?;
        // The clans must run for the game to feed them. The page sends the field
        // each time: it is left out rather than refused.
        let feeds_clans = sent.flag("clanPointsFromRpg")?;
        Ok(SentSettings {
            columns,
            is_on,
            feeds_clans: feeds_clans.filter(|feeds| !feeds || are_clans_on),
        })
    }
}
