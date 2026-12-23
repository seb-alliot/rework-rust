//! `PATCH /clans`: how the clans earn points, what the winners get, when the
//! season runs and how members bet. Turning the clans on or off belongs to the
//! bot, which knows the plan and the modules that follow: it then takes the whole
//! request.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use super::{CLANS, LEVELING, written};
use crate::{
    bot::relay::forward_to_bot,
    common::{
        db::{read_column, set_if_sent},
        format::{is_discord_id, iso_date, merged, strings_in},
        request::json_and_request,
        response::Failure,
        sent_values::{at_least, clamped, date, is_truthy},
    },
    entities::guild,
    guild::{
        access::Own,
        features::sections::{self, Sections},
    },
};

/// The switch of the module.
const ENABLED: &str = "clansEnabled";
/// All that the page of the levels sets: the bonus of the winners.
const SET_BY_LEVELING: [&str; 2] = ["clanRewardXpBoost", "clanRewardXpBoostRate"];

/// The points of a level or of a boost.
const POINTS: RangeInclusive<i32> = 0..=1_000_000;
/// The level whose reward is exact: the first one has none before it.
const REFERENCE_LEVEL: RangeInclusive<i32> = 2..=1000;

const STAKE: RangeInclusive<i32> = 1..=1_000_000;
const USUAL_LEAST_STAKE: i32 = 10;
const USUAL_MOST_STAKE: i32 = 10_000;
const OPEN_BETS: RangeInclusive<i32> = 1..=25;
const HOURS_TO_ACCEPT: RangeInclusive<i32> = 1..=720;
const DEBT: RangeInclusive<i32> = 0..=1_000_000;
const PARTICIPANTS: RangeInclusive<i32> = 2..=50;
const SIDES: RangeInclusive<i32> = 2..=5;
/// What the best bettors of a season get.
const BONUS: RangeInclusive<i32> = 0..=100_000;
/// Set by member, the usual way, or by side.
const STAKE_MODES: [&str; 2] = ["PER_MEMBER", "PER_SIDE"];

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// A date of the season; `None` takes it away.
fn season_date(sent: &Value, refusal: &str) -> Result<Option<NaiveDateTime>, Failure> {
    if !is_truthy(sent) {
        return Ok(None);
    }
    date(sent).map(Some).ok_or_else(|| wrong(&t(refusal)))
}

/// The roles that settle the bets, each once.
fn referees(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    if !sent.is_array() {
        return Err(wrong(&t("api.clan_bet_referees_invalid")));
    }
    let mut ids: Vec<String> = Vec::new();
    for id in strings_in(sent).filter(|id| is_discord_id(id)) {
        if !ids.iter().any(|kept| kept == id) {
            ids.push(id.to_string());
        }
    }
    Ok(Some(ids))
}

/// The settings sent, the others left as they are. The first wrong one, in this
/// order, is the one told.
fn changes_in(sent: &Value) -> Result<guild::ActiveModel, Failure> {
    let switch = |name: &str| {
        let read = |sent: &Value| {
            let why = || wrong(&tf("api.clan_setting_not_a_switch", &[name]));
            sent.as_bool().ok_or_else(why)
        };
        set_if_sent(sent, name, read)
    };
    // The refusal names the least allowed, when its text has a place for it.
    let whole = |name: &str, limits: RangeInclusive<i32>, refusal: &str| {
        let least = *limits.start();
        let read = |sent: &Value| {
            let number = Some(sent).filter(|sent| sent.is_number());
            at_least(number, limits).ok_or_else(|| wrong(&tf(refusal, &[least])))
        };
        set_if_sent(sent, name, read)
    };
    // A channel or a role; an empty one takes it away.
    let id = |name: &str| {
        let read = |sent: &Value| match sent {
            Value::String(id) if !id.is_empty() => Ok(Some(id.clone())),
            sent if is_truthy(sent) => Err(wrong(&t("api.payload_invalid"))),
            _ => Ok(None),
        };
        set_if_sent(sent, name, read)
    };
    let rate = |sent: &Value| {
        let rate = sent.as_f64().filter(|rate| *rate >= 1.0);
        rate.ok_or_else(|| wrong(&t("api.clan_boost_rate_invalid")))
    };
    let stake_mode = |sent: &Value| {
        let mode = sent.as_str().filter(|mode| STAKE_MODES.contains(mode));
        mode.map(str::to_string)
            .ok_or_else(|| wrong(&t("api.clan_bet_stake_mode_invalid")))
    };
    let bonus = |name: &str| whole(name, BONUS, "api.clan_bet_bonus_invalid");

    Ok(guild::ActiveModel {
        clan_auto_assign_on_join: switch("clanAutoAssignOnJoin")?,
        clan_weekly_digest: switch("clanWeeklyDigest")?,
        clan_xp_from_level_up: switch("clanXpFromLevelUp")?,
        clan_xp_per_level_up: whole(
            "clanXpPerLevelUp",
            POINTS,
            "api.clan_points_per_level_invalid",
        )?,
        clan_xp_level_up_proportional: switch("clanXpLevelUpProportional")?,
        clan_xp_reference_level: whole(
            "clanXpReferenceLevel",
            REFERENCE_LEVEL,
            "api.clan_reference_level_invalid",
        )?,
        clan_xp_from_boost: switch("clanXpFromBoost")?,
        clan_xp_per_boost: whole(
            "clanXpPerBoost",
            POINTS,
            "api.clan_points_per_boost_invalid",
        )?,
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
        bet_max_open_per_member: whole(
            "betMaxOpenPerMember",
            OPEN_BETS,
            "api.clan_open_bets_invalid",
        )?,
        bet_accept_window_hours: whole(
            "betAcceptWindowHours",
            HOURS_TO_ACCEPT,
            "api.clan_bet_hours_to_accept_invalid",
        )?,
        bet_max_debt: whole("betMaxDebt", DEBT, "api.clan_bet_debt_cap_invalid")?,
        bet_allow_pool: switch("betAllowPool")?,
        bet_allow_teams: switch("betAllowTeams")?,
        bet_allow_open: switch("betAllowOpen")?,
        bet_stake_mode: set_if_sent(sent, "betStakeMode", stake_mode)?,
        bet_max_participants: whole(
            "betMaxParticipants",
            PARTICIPANTS,
            "api.clan_bet_participants_invalid",
        )?,
        bet_max_sides: whole("betMaxSides", SIDES, "api.clan_bet_sides_invalid")?,
        bet_season_reward_enabled: switch("betSeasonRewardEnabled")?,
        bet_season_reward_role_id: id("betSeasonRewardRoleId")?,
        bet_reward_top1: bonus("betRewardTop1")?,
        bet_reward_top2: bonus("betRewardTop2")?,
        bet_reward_top3: bonus("betRewardTop3")?,
        ..Default::default()
    })
}

/// Refuses a season that would end before it starts: its length is that of all
/// the next ones. A date left out is the one in place.
fn check_season(changes: &guild::ActiveModel, current: &guild::Model) -> Result<(), Failure> {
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
            Err(wrong(&t("api.clan_season_ends_too_early")))
        }
        _ => Ok(()),
    }
}

/// The least and the most a member may stake, in that order whichever was sent
/// first: the other way round, no bet would be possible.
fn stakes(least: i32, most: i32) -> (i32, i32) {
    let (least, most) = (within(least, &STAKE), within(most, &STAKE));
    (Ord::min(least, most), Ord::max(least, most))
}

/// Both stakes, as soon as one is sent: the other is the one in place.
fn set_stakes(sent: &Value, current: &guild::Model, changes: &mut guild::ActiveModel) {
    let (least, most) = (sent.get("betMinStake"), sent.get("betMaxStake"));
    if least.is_none() && most.is_none() {
        return;
    }
    let read = |sent: Option<&Value>, kept: i32, usual: i32| {
        let sent = sent.filter(|sent| !Value::is_null(sent));
        sent.map_or(kept, |sent| clamped(Some(sent), STAKE, usual))
    };
    let (least, most) = stakes(
        read(least, current.bet_min_stake, USUAL_LEAST_STAKE),
        read(most, current.bet_max_stake, USUAL_MOST_STAKE),
    );
    changes.bet_min_stake = Set(least);
    changes.bet_max_stake = Set(most);
}

fn within(value: i32, limits: &RangeInclusive<i32>) -> i32 {
    Ord::clamp(value, *limits.start(), *limits.end())
}

/// The settings in force, those of the bets brought back within their limits.
fn shown(guild: &guild::Model) -> Value {
    let (least_stake, most_stake) = stakes(guild.bet_min_stake, guild.bet_max_stake);
    let stake_mode = STAKE_MODES
        .into_iter()
        .find(|mode| *mode == guild.bet_stake_mode)
        .unwrap_or(STAKE_MODES[0]);
    merged([
        json!({
            "clansEnabled": guild.clans_enabled,
            "clanAutoAssignOnJoin": guild.clan_auto_assign_on_join,
            "clanWeeklyDigest": guild.clan_weekly_digest,
            "clanXpFromLevelUp": guild.clan_xp_from_level_up,
            "clanXpPerLevelUp": guild.clan_xp_per_level_up,
            "clanXpLevelUpProportional": guild.clan_xp_level_up_proportional,
            "clanXpReferenceLevel": guild.clan_xp_reference_level,
            "clanXpFromBoost": guild.clan_xp_from_boost,
            "clanXpPerBoost": guild.clan_xp_per_boost,
            "clanAnnouncementChannelId": guild.clan_announcement_channel_id,
            "clanPointsFeedChannelId": guild.clan_points_feed_channel_id,
            "clanRewardGiveaway": guild.clan_reward_giveaway,
            "clanRewardXpBoost": guild.clan_reward_xp_boost,
            "clanRewardXpBoostRate": guild.clan_reward_xp_boost_rate,
            "clanRewardLeaderRole": guild.clan_reward_leader_role,
            "clanSeasonStartsAt": guild.clan_season_starts_at.as_ref().map(iso_date),
            "clanSeasonEndsAt": guild.clan_season_ends_at.as_ref().map(iso_date),
        }),
        json!({
            "betsEnabled": guild.bets_enabled,
            "betChannelId": guild.bet_channel_id,
            "betAnnouncementChannelId": guild.bet_announcement_channel_id,
            "betMinStake": least_stake,
            "betMaxStake": most_stake,
            "betMaxOpenPerMember": within(guild.bet_max_open_per_member, &OPEN_BETS),
            "betAcceptWindowHours": within(guild.bet_accept_window_hours, &HOURS_TO_ACCEPT),
            "betAllowDebt": guild.bet_allow_debt,
            "betMaxDebt": within(guild.bet_max_debt, &DEBT),
            "betDebtResetOnSeason": guild.bet_debt_reset_on_season,
            "betResolverRoleIds": guild.bet_resolver_role_ids.as_deref().unwrap_or_default(),
            "betAllowPool": guild.bet_allow_pool,
            "betAllowTeams": guild.bet_allow_teams,
            "betAllowOpen": guild.bet_allow_open,
            "betStakeMode": stake_mode,
            "betMaxParticipants": within(guild.bet_max_participants, &PARTICIPANTS),
            "betMaxSides": within(guild.bet_max_sides, &SIDES),
            "betSeasonRewardEnabled": guild.bet_season_reward_enabled,
            "betSeasonRewardRoleId": guild.bet_season_reward_role_id,
            "betRewardTop1": within(guild.bet_reward_top1, &BONUS),
            "betRewardTop2": within(guild.bet_reward_top2, &BONUS),
            "betRewardTop3": within(guild.bet_reward_top3, &BONUS),
        }),
    ])
}

/// Whether something else than the bonus of the winners is sent.
fn goes_beyond_leveling(sent: &Value) -> bool {
    let sent = sent.as_object();
    sent.is_some_and(|sent| {
        sent.keys()
            .any(|name| !SET_BY_LEVELING.contains(&name.as_str()))
    })
}

/// `PATCH /clans`: only what is sent changes.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of(db, &member, CLANS).await?;
    let sets_clans = member.access.can_manage_settings() || sections.rights(CLANS).can_configure;
    if !sets_clans && !sections.rights(LEVELING).can_configure {
        return Err(sections::admins_only());
    }
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    if !sets_clans && goes_beyond_leveling(&sent) {
        let why = json!({
            "error": t("api.forbidden"),
            "code": "feature_denied",
            "featureKey": CLANS,
        });
        return Err(Failure::Refused(StatusCode::FORBIDDEN, why));
    }
    if let Some(enabled) = sent.get(ENABLED) {
        let owner = (guild::Column::Id, guild_id);
        let current = read_column::<guild::Entity, bool>(db, guild::Column::ClansEnabled, owner);
        if *enabled != Value::Bool(current.await?.unwrap_or(false)) {
            return Ok(forward_to_bot(request).await);
        }
    }
    let mut changes = changes_in(&sent)?;

    // These settings belong to the server itself, in a network too.
    let transaction = db.begin().await?;
    let current = guild::Entity::find_by_id(guild_id)
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found")))?;
    check_season(&changes, &current)?;
    set_stakes(&sent, &current, &mut changes);
    let saved = if changes.is_changed() {
        changes.id = Set(guild_id.to_string());
        changes.update(&transaction).await?
    } else if sent.get(ENABLED).is_some() {
        current
    } else {
        return Err(wrong(&t("api.no_valid_data_to_update")));
    };
    transaction.commit().await?;

    let details = format!(
        "Paramètres clans mis à jour. Activé: {}, Auto-assignation à la jointure: {}, \
         XP Level Up: {} ({} pts)",
        saved.clans_enabled,
        saved.clan_auto_assign_on_join,
        saved.clan_xp_from_level_up,
        saved.clan_xp_per_level_up,
    );
    written(
        &engine,
        &member,
        "Mise à jour configuration Clans",
        &details,
    )
    .await;
    Ok(Json(shown(&saved)).into_response())
}
