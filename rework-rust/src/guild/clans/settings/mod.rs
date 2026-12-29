//! `PATCH /clans`, and what the tabs of the page send, by the rules of
//! `formulaires::clans::ClansSettings`: how the clans earn points, what the winners
//! get, when the season runs and how members bet.
mod sent_settings;
mod settings_in_force;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{CLANS, LEVELING, record_write};
use crate::formulaires::ClansSettings;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;
use form_shared::{first_refusal, save_in_row};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    modules::switch,
};
use sent_settings::{changes_in, check_season, set_stakes};
pub(crate) use settings_in_force::{ServerClans, ShownSettings, settings_as_json};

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
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sets_clans = sets_clans(db, &member).await?;
    if !sets_clans && goes_beyond_leveling(&sent) {
        return Err(not_theirs());
    }
    let mut changes = changes_in(&sent)?;
    let enabled = match sent.get(ENABLED) {
        None => None,
        Some(Value::Bool(enabled)) => Some(*enabled),
        Some(_) => {
            let why = tf("api.clan_setting_not_a_switch", &[ENABLED]);
            return Err(bad_request(&why));
        }
    };
    if !changes.is_changed() && enabled.is_none() {
        return Err(bad_request(&t("api.no_valid_data_to_update")));
    }
    if let Some(enabled) = enabled {
        let current: Option<ServerClans> = guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await?;
        let current = current.ok_or_else(unknown_server)?;
        check_season(&changes, &current)?;
        // Only when it changes: the page sends the switch at each save.
        if current.clans_enabled != enabled {
            switch::change(&engine, guild_id, CLANS, enabled).await?;
        }
    }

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
    } else {
        current
    };
    transaction.commit().await?;

    finish(&engine, &member, &saved).await;
    Ok(Json(settings_as_json(&saved)).into_response())
}
