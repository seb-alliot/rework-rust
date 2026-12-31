//! The settings as sent, read and checked.
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use super::settings_in_force::ServerClans;
use crate::formulaires::{Bounded, ClansSettings};
use base_database::db::set_if_sent;
use base_web::response::Failure;
use base_writing::{
    format::strings_in,
    sent_values::{at_least, clamped, date, is_truthy},
};
use entities_servers::guild;
use form_shared::camel_case;

const USUAL_LEAST_STAKE: i32 = 10;

const USUAL_MOST_STAKE: i32 = 10_000;

/// A date of the season; `None` takes it away.
fn season_date(sent: &Value, refusal: &str) -> Result<Option<NaiveDateTime>, Failure> {
    if !is_truthy(sent) {
        return Ok(None);
    }
    date(sent).map(Some).ok_or_else(|| Failure::wrong(refusal))
}

/// The roles that settle the bets, each once.
fn referees(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    if !sent.is_array() {
        return Err(Failure::wrong("api.clan_bet_referees_invalid"));
    }
    Ok(Some(ClansSettings::referees(strings_in(sent))))
}

/// The settings sent, the others left as they are. The first wrong one, in this
/// order, is the one told.
pub(super) fn changes_in(sent: &Value) -> Result<guild::ActiveModel, Failure> {
    let switch = |name: &str| {
        let read = |sent: &Value| {
            let why = || Failure::wrong_saying(&tf("api.clan_setting_not_a_switch", &[name]));
            sent.as_bool().ok_or_else(why)
        };
        set_if_sent(sent, name, read)
    };
    let whole = |number: &Bounded| {
        let read = |sent: &Value| {
            let sent = Some(sent).filter(|sent| sent.is_number());
            at_least(sent, number.least..=number.most)
                .ok_or_else(|| Failure::wrong_saying(&number.refusal()))
        };
        set_if_sent(sent, &camel_case(number.column), read)
    };
    // A channel or a role; an empty one takes it away.
    let id = |name: &str| {
        let read = |sent: &Value| match sent {
            Value::String(id) if !id.is_empty() => Ok(Some(id.clone())),
            sent if is_truthy(sent) => Err(Failure::wrong("api.payload_invalid")),
            _ => Ok(None),
        };
        set_if_sent(sent, name, read)
    };
    let rate = |sent: &Value| {
        let rate = sent.as_f64().filter(|rate| *rate >= 1.0);
        rate.ok_or_else(|| Failure::wrong("api.clan_boost_rate_invalid"))
    };
    let stake_mode = |sent: &Value| {
        let mode = sent
            .as_str()
            .filter(|mode| ClansSettings::STAKE_MODES.contains(mode));
        mode.map(str::to_string)
            .ok_or_else(|| Failure::wrong("api.clan_bet_stake_mode_invalid"))
    };

    Ok(guild::ActiveModel {
        clan_auto_assign_on_join: switch("clanAutoAssignOnJoin")?,
        clan_weekly_digest: switch("clanWeeklyDigest")?,
        clan_xp_from_level_up: switch("clanXpFromLevelUp")?,
        clan_xp_per_level_up: whole(&ClansSettings::POINTS_PER_LEVEL)?,
        clan_xp_level_up_proportional: switch("clanXpLevelUpProportional")?,
        clan_xp_reference_level: whole(&ClansSettings::REFERENCE_LEVEL)?,
        clan_xp_from_boost: switch("clanXpFromBoost")?,
        clan_xp_per_boost: whole(&ClansSettings::POINTS_PER_BOOST)?,
        clan_announcement_channel_id: id("clanAnnouncementChannelId")?,
        clan_points_feed_channel_id: id("clanPointsFeedChannelId")?,
        clan_reward_giveaway: switch("clanRewardGiveaway")?,
        clan_reward_xp_boost: switch("clanRewardXpBoost")?,
        clan_reward_xp_boost_rate: set_if_sent(sent, "clanRewardXpBoostRate", rate)?,
        clan_reward_leader_role: switch("clanRewardLeaderRole")?,
        clan_season_starts_at: set_if_sent(sent, "clanSeasonStartsAt", |sent| {
            season_date(sent, "api.clan_season_start_invalid")
        })?,
        clan_season_ends_at: set_if_sent(sent, "clanSeasonEndsAt", |sent| {
            season_date(sent, "api.clan_season_end_invalid")
        })?,
        bets_enabled: switch("betsEnabled")?,
        bet_allow_debt: switch("betAllowDebt")?,
        bet_debt_reset_on_season: switch("betDebtResetOnSeason")?,
        bet_channel_id: id("betChannelId")?,
        bet_announcement_channel_id: id("betAnnouncementChannelId")?,
        bet_resolver_role_ids: set_if_sent(sent, "betResolverRoleIds", referees)?,
        bet_max_open_per_member: whole(&ClansSettings::OPEN_BETS)?,
        bet_accept_window_hours: whole(&ClansSettings::HOURS_TO_ACCEPT)?,
        bet_max_debt: whole(&ClansSettings::DEBT)?,
        bet_allow_pool: switch("betAllowPool")?,
        bet_allow_teams: switch("betAllowTeams")?,
        bet_allow_open: switch("betAllowOpen")?,
        bet_stake_mode: set_if_sent(sent, "betStakeMode", stake_mode)?,
        bet_max_participants: whole(&ClansSettings::PARTICIPANTS)?,
        bet_max_sides: whole(&ClansSettings::SIDES)?,
        bet_season_reward_enabled: switch("betSeasonRewardEnabled")?,
        bet_season_reward_role_id: id("betSeasonRewardRoleId")?,
        bet_reward_top1: whole(&ClansSettings::FIRST_BONUS)?,
        bet_reward_top2: whole(&ClansSettings::SECOND_BONUS)?,
        bet_reward_top3: whole(&ClansSettings::THIRD_BONUS)?,
        ..Default::default()
    })
}

/// Refuses a season that would end before it starts: its length is that of all
/// the next ones. A date left out is the one in place.
pub(super) fn check_season(
    changes: &guild::ActiveModel,
    current: &ServerClans,
) -> Result<(), Failure> {
    let (starts, ends) = (&changes.clan_season_starts_at, &changes.clan_season_ends_at);
    if !starts.is_set() && !ends.is_set() {
        return Ok(());
    }
    let starts = starts.try_as_ref().copied();
    let starts = starts.unwrap_or(current.clan_season_starts_at);
    let ends = ends.try_as_ref().copied();
    let ends = ends.unwrap_or(current.clan_season_ends_at);
    match (starts, ends) {
        (Some(starts), Some(ends)) if ends <= starts => {
            Err(Failure::wrong("api.clan_season_ends_too_early"))
        }
        _ => Ok(()),
    }
}

/// Both stakes, as soon as one is sent: the other is the one in place.
pub(super) fn set_stakes(sent: &Value, current: &ServerClans, changes: &mut guild::ActiveModel) {
    let (least, most) = (sent.get("betMinStake"), sent.get("betMaxStake"));
    if least.is_none() && most.is_none() {
        return;
    }
    let read = |sent: Option<&Value>, kept: i32, usual: i32| {
        let sent = sent.filter(|sent| !Value::is_null(sent));
        sent.map_or(kept, |sent| {
            clamped(Some(sent), 1..=ClansSettings::HIGHEST_STAKE, usual)
        })
    };
    let (least, most) = ClansSettings::stakes(
        read(least, current.bet_min_stake, USUAL_LEAST_STAKE),
        read(most, current.bet_max_stake, USUAL_MOST_STAKE),
    );
    changes.bet_min_stake = Set(least);
    changes.bet_max_stake = Set(most);
}

pub(super) fn number_within(value: i32, limits: &Bounded) -> i32 {
    Ord::clamp(value, limits.least, limits.most)
}
