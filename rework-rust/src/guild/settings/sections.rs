//! The sections of the dashboard: where the bot writes for each, and who may use it.
use runique::sea_orm::{
    ActiveValue::{self, Unchanged},
    TransactionTrait,
};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use std::collections::BTreeMap;

use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_settings::{
    dashboard_feature_config as section, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, notification_target as target,
};
use forms_management_center::{RIGHTS, Rights, keys, replace_keys, replace_roles};
use guild_core::{access::InGuild, journal, modules::is_restricted, staff_rows};

const JOURNAL: &str = "Configuration";

#[derive(Deserialize)]
pub struct SectionInPath {
    key: String,
}

fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

async fn section_of(db: &ADb, guild_id: &str, key: &str) -> Result<section::Model, Failure> {
    let found = search!(section::Entity => GuildId eq guild_id, FeatureKey eq key)
        .first(db)
        .await?;
    found.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.section_not_found")))
}

/// The line of a section with its rules by level and who it warns, and by role when
/// `with_roles`.
async fn shown(db: &ADb, line: &section::Model, with_roles: bool) -> Result<Value, DbErr> {
    let id = line.id.as_str();
    let (levels, targets) = tokio::try_join!(
        search!(level_rule::Entity => FeatureId eq id, asc StaffRoleLevel).all(db),
        search!(target::Entity => FeatureId eq id).all(db),
    )?;
    let mut shown = staff_rows::settings(line);
    let levels: Vec<Value> = levels.iter().map(staff_rows::level_rule).collect();
    let targets = targets.iter().map(staff_rows::notification_target);
    shown["roleAccess"] = levels.into();
    shown["notificationTargets"] = targets.collect::<Vec<_>>().into();
    if with_roles {
        let roles = search!(role_rule::Entity => FeatureId eq id, asc RoleId)
            .all(db)
            .await?;
        let roles: Vec<Value> = roles.iter().map(staff_rows::role_rule).collect();
        shown["roleAccessByRole"] = roles.into();
    }
    Ok(shown)
}

/// A text sent, or none for `null`; what isn't sent stays.
fn text_sent(sent: &Value, name: &str) -> Result<ActiveValue<Option<String>>, Failure> {
    match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Null) => Ok(Set(None)),
        Some(Value::String(text)) => Ok(Set(Some(text.clone()))),
        Some(_) => Err(refused("api.section_settings_invalid")),
    }
}

fn switch_sent(sent: &Value, name: &str) -> Result<ActiveValue<bool>, Failure> {
    match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Bool(is_on)) => Ok(Set(*is_on)),
        Some(_) => Err(refused("api.section_settings_invalid")),
    }
}

/// `PATCH /notifications/features/{key}`: where the bot writes for the section, the role
/// it warns and what the section keeps. Turning a module on isn't done here: other
/// modules follow, and its plan is checked.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SectionInPath { key }): Path<SectionInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    if !is_truthy(&body) {
        return Err(refused("api.section_settings_invalid"));
    }
    if body.get("enabled").is_some() {
        let why = t("api.section_switched_elsewhere");
        let code = Some("use_module_route");
        return Err(Failure::refused_with(StatusCode::BAD_REQUEST, &why, code));
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let line = section_of(db, guild_id, &key).await?;
    let mut changes = section::ActiveModel {
        id: Unchanged(line.id),
        channel_id: text_sent(&body, "channelId")?,
        secondary_channel_id: text_sent(&body, "secondaryChannelId")?,
        required_role_id: text_sent(&body, "requiredRoleId")?,
        notification_role_id: text_sent(&body, "notificationRoleId")?,
        notify_via_discord_channel: switch_sent(&body, "notifyViaDiscordChannel")?,
        notify_via_dm: switch_sent(&body, "notifyViaDM")?,
        logging_enabled: switch_sent(&body, "loggingEnabled")?,
        user_activity_tracking: switch_sent(&body, "userActivityTracking")?,
        ..Default::default()
    };
    if is_truthy(&body["metadata"]) {
        changes.metadata = Set(Some(body["metadata"].clone()));
    }
    if !are_of_server(guild_id, &changes).await? {
        return Err(refused("api.choice_not_on_server"));
    }
    let line = changes.update(db).await?;

    forget_server_at_once(&engine, guild_id).await;
    let details = format!("Configuration du module \"{key}\" mise à jour.");
    journal::note_by_hand(db, &member, JOURNAL, "Mise à jour module", &details).await;
    let config = shown(db, &line, false).await?;
    Ok(Json(json!({ "ok": true, "config": config })).into_response())
}

/// Whether the channels and roles chosen are the server's: one of another server would
/// send the bot there. An empty one is none.
async fn are_of_server(guild_id: &str, changes: &section::ActiveModel) -> Result<bool, Failure> {
    let chosen = |value: &ActiveValue<Option<String>>| {
        let id = value.try_as_ref().cloned().flatten();
        id.filter(|id| !id.is_empty())
    };
    let channels = [&changes.channel_id, &changes.secondary_channel_id].map(chosen);
    let roles = [&changes.required_role_id, &changes.notification_role_id].map(chosen);
    if channels.iter().chain(&roles).all(Option::is_none) {
        return Ok(true);
    }
    let server = server::read_again(guild_id).await?;
    let Some(server) = &*server else {
        return Ok(false);
    };
    let has_role = |id: &String| server.roles.iter().any(|role| role.id == *id);
    Ok(channels
        .iter()
        .flatten()
        .all(|id| server.channel(id).is_some())
        && roles.iter().flatten().all(has_role))
}

/// The rights `list` gives, by the identifier `holder` names.
fn rules_in(list: &Value, holder: &str) -> Result<BTreeMap<String, Rights>, Failure> {
    let list = list
        .as_array()
        .ok_or_else(|| refused("api.section_rules_invalid"))?;
    let rules = list.iter().map(|rule| {
        let id = rule[holder].as_str()?.to_string();
        Some((id, RIGHTS.map(|right| rule[right] == Value::Bool(true))))
    });
    let rules: Option<BTreeMap<_, _>> = rules.collect();
    rules.ok_or_else(|| refused("api.section_rules_invalid"))
}

/// A module that decides alone who reaches it takes no rule.
fn check_open(key: &str) -> Result<(), Failure> {
    if is_restricted(key) {
        let why = t("api.section_restricted");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Ok(())
}

/// `PUT /management/features/{key}/role-access`: `{ roleAccessConfigs }`, the rules of
/// every role in the section.
pub async fn replace_role_rules(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SectionInPath { key }): Path<SectionInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_open(&key)?;
    let rules = rules_in(&body["roleAccessConfigs"], "roleId")?;
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let line = section_of(db, guild_id, &key).await?;
    // A role deleted, or held by a bot, can't have a rule: nobody could take it away.
    // Discord out of reach, all are kept.
    let server = server::server(guild_id).await.ok();
    let may_hold = |id: &str| match server.as_deref() {
        Some(Some(server)) => server
            .roles
            .iter()
            .any(|role| role.id == id && !role.managed),
        _ => true,
    };
    let count = rules.len();
    let kept = rules.into_iter().filter(|(role, _)| may_hold(role));
    let transaction = db.begin().await?;
    replace_roles(&transaction, guild_id, &line.id, kept).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, live_updates::ROLE_ACCESS);
    let details = format!("Accès rôles pour le module \"{key}\" mis à jour ({count} rôles).");
    journal::note_by_hand(db, &member, JOURNAL, "Mise à jour accès rôle", &details).await;
    let config = shown(db, &line, true).await?;
    Ok(Json(json!({ "ok": true, "config": config })).into_response())
}

/// `PUT /management/features/{key}/key-access`: `{ keyAccessConfigs }`, the same for the
/// MCP keys.
pub async fn replace_key_rules(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SectionInPath { key }): Path<SectionInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_open(&key)?;
    let rules = rules_in(&body["keyAccessConfigs"], "keyId")?;
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    section_of(db, guild_id, &key).await?;
    let count = rules.len();
    let transaction = db.begin().await?;
    // A key of another server can't have a rule here.
    let own = keys(&transaction, guild_id).await?;
    let kept = rules.into_iter().filter(|(id, _)| own.contains_key(id));
    replace_keys(&transaction, guild_id, &key, kept).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    let details = format!("Accès des clés MCP pour le module \"{key}\" mis à jour ({count} clés).");
    let action = "Mise à jour accès clés MCP";
    journal::note_by_hand(db, &member, JOURNAL, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
