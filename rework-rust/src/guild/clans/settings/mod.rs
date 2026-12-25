//! `PATCH /clans`, and what the tabs of the page send, by the rules of
//! `formulaires::clans::ClansSettings`: how the clans earn points, what the winners
//! get, when the season runs and how members bet. Turning the clans on or off belongs
//! to the bot, which knows the plan and the modules that follow: it then takes the
//! whole request.
mod sent_settings;

use runique::prelude::Serialize;
use runique::{
    axum::{body::Body, http},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{CLANS, LEVELING, record_write};
use crate::formulaires::ClansSettings;
use base::{
    bot::relay::forward_to_bot,
    common::{
        database::db::read_column,
        web::{request::json_and_request, response::Failure},
        writing::format::iso_date,
    },
};
use entities_servers::guild;
use form_shared::{first_refusal, save_in_row};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
};
use sent_settings::{changes_in, check_season, number_within, set_stakes};

/// The switch of the module.
const ENABLED: &str = "clansEnabled";

/// All that the page of the levels sets: the bonus of the winners.
const SET_BY_LEVELING: [&str; 2] = ["clanRewardXpBoost", "clanRewardXpBoostRate"];

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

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

/// The settings in force, those of the bets brought back within their limits.
fn settings_as_json(guild: &guild::Model) -> ShownSettings<'_> {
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

/// Whether something else than the bonus of the winners is sent.
fn goes_beyond_leveling(sent: &Value) -> bool {
    let sent = sent.as_object();
    sent.is_some_and(|sent| {
        sent.keys()
            .any(|name| !SET_BY_LEVELING.contains(&name.as_str()))
    })
}

/// Whether the member may set everything, or only the bonus of the winners; refuses one
/// who sets neither.
async fn sets_clans(db: &ADb, member: &InGuild) -> Result<bool, Failure> {
    let sections = Sections::of(db, member, CLANS).await?;
    let sets_clans = member.access.can_manage_settings() || sections.rights(CLANS).can_configure;
    if !sets_clans && !sections.rights(LEVELING).can_configure {
        return Err(sections::admins_only());
    }
    Ok(sets_clans)
}

fn not_theirs() -> Failure {
    let why = json!({
        "error": t("api.forbidden"),
        "code": "feature_denied",
        "featureKey": CLANS,
    });
    Failure::Refused(StatusCode::FORBIDDEN, why)
}

/// The server, which nobody else changes until the end of `transaction`.
async fn held(transaction: &DatabaseTransaction, guild_id: &str) -> Result<guild::Model, Failure> {
    let current = guild::Entity::find_by_id(guild_id)
        .lock_exclusive()
        .one(transaction)
        .await?;
    current.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found")))
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, saved: &guild::Model) {
    let details = format!(
        "Paramètres clans mis à jour. Activé: {}, Auto-assignation à la jointure: {}, \
         XP Level Up: {} ({} pts)",
        saved.clans_enabled,
        saved.clan_auto_assign_on_join,
        saved.clan_xp_from_level_up,
        saved.clan_xp_per_level_up,
    );
    record_write(engine, member, "Mise à jour configuration Clans", &details).await;
}

/// Saves the part of the settings the page `sent`.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: ClansSettings,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    if !sets_clans(db, member).await? {
        return Err(not_theirs());
    }
    // These settings belong to the server itself, in a network too.
    let transaction = db.begin().await?;
    let current = held(&transaction, guild_id).await?;
    sent.complete_stakes(current.bet_min_stake, current.bet_max_stake);
    save_in_row(sent.forms_mut(), ClansSettings::NAME, "id", guild_id);
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(bad_request(&first_refusal(form.forms()))),
    };
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(bad_request(&first_refusal(form.forms())));
    }
    let saved = held(&transaction, guild_id).await?;
    transaction.commit().await?;
    finish(engine, member, &saved).await;
    Ok(Json(settings_as_json(&saved)).into_response())
}

/// `PATCH /clans`: only what is sent changes.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sets_clans = sets_clans(db, &member).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    if !sets_clans && goes_beyond_leveling(&sent) {
        return Err(not_theirs());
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
    let current = held(&transaction, guild_id).await?;
    check_season(&changes, &current)?;
    set_stakes(&sent, &current, &mut changes);
    let saved = if changes.is_changed() {
        changes.id = Set(guild_id.to_string());
        changes.update(&transaction).await?
    } else if sent.get(ENABLED).is_some() {
        current
    } else {
        return Err(bad_request(&t("api.no_valid_data_to_update")));
    };
    transaction.commit().await?;

    finish(&engine, &member, &saved).await;
    Ok(Json(settings_as_json(&saved)).into_response())
}
