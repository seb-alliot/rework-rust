//! `PATCH /clans`, and what the tabs of the page send, by the rules of
//! `formulaires::clans::ClansSettings`: how the clans earn points, what the winners
//! get, when the season runs and how members bet. Turning the clans on or off belongs
//! to the bot, which knows the plan and the modules that follow: it then takes the
//! whole request.
mod sent_settings;
mod settings_in_force;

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
use base_bot::relay::forward_to_bot;
use base_database::db::{now, read_column};
use base_web::{request::json_and_request, response::Failure};
use entities_servers::guild;
use form_shared::{first_refusal, save_in_row};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
};
use sent_settings::{changes_in, check_season, set_stakes};
use settings_in_force::{ServerClans, settings_as_json};

/// The switch of the module.
const ENABLED: &str = "clansEnabled";

/// All that the page of the levels sets: the bonus of the winners.
const SET_BY_LEVELING: [&str; 2] = ["clanRewardXpBoost", "clanRewardXpBoostRate"];

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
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
async fn held(transaction: &DatabaseTransaction, guild_id: &str) -> Result<ServerClans, Failure> {
    let current = guild::Entity::find_by_id(guild_id)
        .lock_exclusive()
        .into_partial_model()
        .one(transaction)
        .await?;
    current.ok_or_else(unknown_server)
}

/// The least and the most a bet of the server takes, held the same way.
async fn held_stakes(
    transaction: &DatabaseTransaction,
    guild_id: &str,
) -> Result<(i32, i32), Failure> {
    let current = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([guild::Column::BetMinStake, guild::Column::BetMaxStake])
        .lock_exclusive()
        .into_tuple()
        .one(transaction)
        .await?;
    current.ok_or_else(unknown_server)
}

fn unknown_server() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found"))
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, saved: &ServerClans) {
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
    let transaction = request.db_atomic().await?;
    let (least_stake, most_stake) = held_stakes(&transaction, guild_id).await?;
    sent.complete_stakes(least_stake, most_stake);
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
        changes.updated_at = Set(now());
        guild::Entity::update_many()
            .set(changes)
            .filter(guild::Column::Id.eq(guild_id))
            .exec(&transaction)
            .await?;
        held(&transaction, guild_id).await?
    } else if sent.get(ENABLED).is_some() {
        current
    } else {
        return Err(bad_request(&t("api.no_valid_data_to_update")));
    };
    transaction.commit().await?;

    finish(&engine, &member, &saved).await;
    Ok(Json(settings_as_json(&saved)).into_response())
}
