//! The settings in force, as the database holds them and as the page reads them.
use runique::{
    prelude::{Serialize, *},
    sea_orm::DerivePartialModel,
};

use super::sent_settings::number_within;
use crate::formulaires::ClansSettings;
use base_writing::format::iso_date;
use entities_servers::guild;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub clans_enabled: bool,
    pub clan_auto_assign_on_join: bool,
    pub clan_weekly_digest: bool,
    pub clan_xp_from_level_up: bool,
    pub clan_xp_per_level_up: i32,
    pub clan_xp_level_up_proportional: bool,
    pub clan_xp_reference_level: i32,
    pub clan_xp_from_boost: bool,
    pub clan_xp_per_boost: i32,
    pub clan_announcement_channel_id: Option<&'a str>,
    pub clan_points_feed_channel_id: Option<&'a str>,
    pub clan_reward_giveaway: bool,
    pub clan_reward_xp_boost: bool,
    pub clan_reward_xp_boost_rate: f64,
    pub clan_reward_leader_role: bool,
    pub clan_season_starts_at: Option<String>,
    pub clan_season_ends_at: Option<String>,
    pub bets_enabled: bool,
    pub bet_channel_id: Option<&'a str>,
    pub bet_announcement_channel_id: Option<&'a str>,
    pub bet_min_stake: i32,
    pub bet_max_stake: i32,
    pub bet_max_open_per_member: i32,
    pub bet_accept_window_hours: i32,
    pub bet_allow_debt: bool,
    pub bet_max_debt: i32,
    pub bet_debt_reset_on_season: bool,
    pub bet_resolver_role_ids: &'a [String],
    pub bet_allow_pool: bool,
    pub bet_allow_teams: bool,
    pub bet_allow_open: bool,
    pub bet_stake_mode: &'a str,
    pub bet_max_participants: i32,
    pub bet_max_sides: i32,
    pub bet_season_reward_enabled: bool,
    pub bet_season_reward_role_id: Option<&'a str>,
    pub bet_reward_top1: i32,
    pub bet_reward_top2: i32,
    pub bet_reward_top3: i32,
}

/// The settings as the row of the server holds them, without its other columns.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub(crate) struct ServerClans {
    pub(super) clans_enabled: bool,
    pub(super) clan_auto_assign_on_join: bool,
    pub(super) clan_weekly_digest: bool,
    pub(super) clan_xp_from_level_up: bool,
    pub(super) clan_xp_per_level_up: i32,
    pub(super) clan_xp_level_up_proportional: bool,
    pub(super) clan_xp_reference_level: i32,
    pub(super) clan_xp_from_boost: bool,
    pub(super) clan_xp_per_boost: i32,
    pub(super) clan_announcement_channel_id: Option<String>,
    pub(super) clan_points_feed_channel_id: Option<String>,
    pub(super) clan_reward_giveaway: bool,
    pub(super) clan_reward_xp_boost: bool,
    pub(super) clan_reward_xp_boost_rate: f64,
    pub(super) clan_reward_leader_role: bool,
    pub(super) clan_season_starts_at: Option<NaiveDateTime>,
    pub(super) clan_season_ends_at: Option<NaiveDateTime>,
    pub(super) bets_enabled: bool,
    pub(super) bet_channel_id: Option<String>,
    pub(super) bet_announcement_channel_id: Option<String>,
    pub(super) bet_min_stake: i32,
    pub(super) bet_max_stake: i32,
    pub(super) bet_max_open_per_member: i32,
    pub(super) bet_accept_window_hours: i32,
    pub(super) bet_allow_debt: bool,
    pub(super) bet_max_debt: i32,
    pub(super) bet_debt_reset_on_season: bool,
    pub(super) bet_resolver_role_ids: Option<Vec<String>>,
    pub(super) bet_allow_pool: bool,
    pub(super) bet_allow_teams: bool,
    pub(super) bet_allow_open: bool,
    pub(super) bet_stake_mode: String,
    pub(super) bet_max_participants: i32,
    pub(super) bet_max_sides: i32,
    pub(super) bet_season_reward_enabled: bool,
    pub(super) bet_season_reward_role_id: Option<String>,
    pub(super) bet_reward_top1: i32,
    pub(super) bet_reward_top2: i32,
    pub(super) bet_reward_top3: i32,
}

/// The settings in force, those of the bets brought back within their limits.
pub(crate) fn settings_as_json(guild: &ServerClans) -> ShownSettings<'_> {
    let (least_stake, most_stake) = ClansSettings::stakes(guild.bet_min_stake, guild.bet_max_stake);
    let stake_mode = ClansSettings::STAKE_MODES
        .into_iter()
        .find(|mode| *mode == guild.bet_stake_mode)
        .unwrap_or(ClansSettings::STAKE_MODES[0]);
    ShownSettings {
        clans_enabled: guild.clans_enabled,
        clan_auto_assign_on_join: guild.clan_auto_assign_on_join,
        clan_weekly_digest: guild.clan_weekly_digest,
        clan_xp_from_level_up: guild.clan_xp_from_level_up,
        clan_xp_per_level_up: guild.clan_xp_per_level_up,
        clan_xp_level_up_proportional: guild.clan_xp_level_up_proportional,
        clan_xp_reference_level: guild.clan_xp_reference_level,
        clan_xp_from_boost: guild.clan_xp_from_boost,
        clan_xp_per_boost: guild.clan_xp_per_boost,
        clan_announcement_channel_id: guild.clan_announcement_channel_id.as_deref(),
        clan_points_feed_channel_id: guild.clan_points_feed_channel_id.as_deref(),
        clan_reward_giveaway: guild.clan_reward_giveaway,
        clan_reward_xp_boost: guild.clan_reward_xp_boost,
        clan_reward_xp_boost_rate: guild.clan_reward_xp_boost_rate,
        clan_reward_leader_role: guild.clan_reward_leader_role,
        clan_season_starts_at: guild.clan_season_starts_at.as_ref().map(iso_date),
        clan_season_ends_at: guild.clan_season_ends_at.as_ref().map(iso_date),
        bets_enabled: guild.bets_enabled,
        bet_channel_id: guild.bet_channel_id.as_deref(),
        bet_announcement_channel_id: guild.bet_announcement_channel_id.as_deref(),
        bet_min_stake: least_stake,
        bet_max_stake: most_stake,
        bet_max_open_per_member: number_within(
            guild.bet_max_open_per_member,
            &ClansSettings::OPEN_BETS,
        ),
        bet_accept_window_hours: number_within(
            guild.bet_accept_window_hours,
            &ClansSettings::HOURS_TO_ACCEPT,
        ),
        bet_allow_debt: guild.bet_allow_debt,
        bet_max_debt: number_within(guild.bet_max_debt, &ClansSettings::DEBT),
        bet_debt_reset_on_season: guild.bet_debt_reset_on_season,
        bet_resolver_role_ids: guild.bet_resolver_role_ids.as_deref().unwrap_or_default(),
        bet_allow_pool: guild.bet_allow_pool,
        bet_allow_teams: guild.bet_allow_teams,
        bet_allow_open: guild.bet_allow_open,
        bet_stake_mode: stake_mode,
        bet_max_participants: number_within(
            guild.bet_max_participants,
            &ClansSettings::PARTICIPANTS,
        ),
        bet_max_sides: number_within(guild.bet_max_sides, &ClansSettings::SIDES),
        bet_season_reward_enabled: guild.bet_season_reward_enabled,
        bet_season_reward_role_id: guild.bet_season_reward_role_id.as_deref(),
        bet_reward_top1: number_within(guild.bet_reward_top1, &ClansSettings::FIRST_BONUS),
        bet_reward_top2: number_within(guild.bet_reward_top2, &ClansSettings::SECOND_BONUS),
        bet_reward_top3: number_within(guild.bet_reward_top3, &ClansSettings::THIRD_BONUS),
    }
}
