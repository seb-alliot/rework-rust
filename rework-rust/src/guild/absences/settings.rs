//! `/api/dashboard/guilds/{guild_id}/absences/config`: where the absences are
//! announced, and which levels of the staff manage them. `…/absences/approval`:
//! whether they have to be approved.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::TransactionTrait;

use super::{Doing, enter, note, told};
use base_database::db::{create_or_change, now, set_if_present};
use base_web::{request::JsonBody, response::Failure};
use entities_settings::{
    dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, notification_target as target,
};
use guild_core::{
    access::Own,
    staff_rows::{LevelRule, NotificationTarget, RoleRule, SectionSettings},
};

/// The name of the section's line, as the bot writes it.
const SECTION_NAME: &str = "Absences Staff";

/// `GET /absences/config`: the section's line with its rules and whom it
/// notifies; `null` before anything was set.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let Some(saved) = settings_of(&member.guild_id).one(db).await? else {
        return Ok(Json(json!({ "config": null })).into_response());
    };
    let id = saved.id.as_str();
    let (level_rules, role_rules, targets) = tokio::try_join!(
        level_rule::Entity::find()
            .filter(level_rule::Column::FeatureId.eq(id))
            .all(db),
        role_rule::Entity::find()
            .filter(role_rule::Column::FeatureId.eq(id))
            .all(db),
        target::Entity::find()
            .filter(target::Column::FeatureId.eq(id))
            .all(db),
    )?;
    let config = SettingsInFull {
        settings: (&saved).into(),
        role_access: level_rules.iter().map(LevelRule::from).collect(),
        role_access_by_role: role_rules.iter().map(RoleRule::from).collect(),
        notification_targets: targets.iter().map(NotificationTarget::from).collect(),
    };
    Ok(Json(ConfigAnswer { config }).into_response())
}

#[derive(Serialize)]
struct ConfigAnswer<'a> {
    config: SettingsInFull<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsInFull<'a> {
    #[serde(flatten)]
    settings: SectionSettings<'a>,
    role_access: Vec<LevelRule<'a>>,
    role_access_by_role: Vec<RoleRule<'a>>,
    notification_targets: Vec<NotificationTarget<'a>>,
}

/// What the page sends. A field left out, or `null`, keeps what is saved.
struct Sent<'a> {
    manager_levels: Vec<i32>,
    webhook_url: Option<&'a str>,
    channel_id: Option<&'a str>,
    notification_role_id: Option<&'a str>,
    notifies_in_channel: Option<bool>,
}

impl<'a> Sent<'a> {
    fn read(body: &'a Value) -> Option<Self> {
        Some(Self {
            manager_levels: levels_in(body.get("managerRoleLevels"))?,
            webhook_url: text_in(body, "webhookUrl")?,
            channel_id: text_in(body, "channelId")?,
            notification_role_id: text_in(body, "notificationRoleId")?,
            notifies_in_channel: match body.get("notifyViaDiscordChannel") {
                None | Some(Value::Null) => None,
                Some(sent) => Some(sent.as_bool()?),
            },
        })
    }
}

/// The text under `key`; nothing for one left out, `None` for another kind of
/// value.
fn text_in<'a>(body: &'a Value, key: &str) -> Option<Option<&'a str>> {
    match body.get(key) {
        None | Some(Value::Null) => Some(None),
        Some(sent) => sent.as_str().map(Some),
    }
}

/// The levels of the staff that manage the absences, each once; `None` for
/// anything else than a list of whole numbers.
fn levels_in(sent: Option<&Value>) -> Option<Vec<i32>> {
    let Some(sent) = sent.filter(|sent| !sent.is_null()) else {
        return Some(Vec::new());
    };
    let mut levels = Vec::new();
    for level in sent.as_array()? {
        let level = i32::try_from(level.as_i64()?).ok()?;
        if !levels.contains(&level) {
            levels.push(level);
        }
    }
    Some(levels)
}

/// `POST /absences/config`: the levels sent replace the rules by level of the
/// section.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let Some(sent) = Sent::read(&body) else {
        let why = t("api.absence_settings_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let guild_id = member.guild_id.as_str();

    // The rules are replaced with the line they hang on, or not at all.
    let transaction = engine.db.begin().await?;
    let mut metadata = saved_metadata(&transaction, guild_id).await?;
    if let Some(address) = sent.webhook_url {
        metadata["webhookUrl"] = json!(address);
    }
    let row = settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        feature_key: Set(super::ABSENCES.to_string()),
        feature_name: Set(SECTION_NAME.to_string()),
        channel_id: set_if_present(sent.channel_id.map(|id| Some(id.to_string()))),
        notification_role_id: set_if_present(
            sent.notification_role_id.map(|id| Some(id.to_string())),
        ),
        notify_via_discord_channel: set_if_present(sent.notifies_in_channel),
        metadata: Set(Some(metadata)),
        ..Default::default()
    };
    let key = [settings::Column::GuildId, settings::Column::FeatureKey];
    let feature_id = create_or_change(&transaction, row, &key).await?.id;

    level_rule::Entity::delete_many()
        .filter(level_rule::Column::FeatureId.eq(feature_id.as_str()))
        .exec(&transaction)
        .await?;
    if !sent.manager_levels.is_empty() {
        let rules = sent
            .manager_levels
            .iter()
            .map(|level| level_rule::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_id: Set(feature_id.clone()),
                staff_role_level: Set(*level),
                can_view: Set(true),
                can_moderate: Set(true),
                updated_at: Set(now()),
                ..Default::default()
            });
        level_rule::Entity::insert_many(rules)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await?;
    told(&engine, guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What the section's line keeps besides its columns.
async fn saved_metadata<C: ConnectionTrait>(db: &C, guild_id: &str) -> Result<Value, DbErr> {
    let saved = settings_of(guild_id)
        .select_only()
        .column(settings::Column::Metadata)
        .into_tuple::<Option<Value>>()
        .one(db)
        .await?;
    let saved = saved.flatten().filter(Value::is_object);
    Ok(saved.unwrap_or_else(|| json!({})))
}

/// `PUT /absences/approval`: `{ requireApproval }`. Apart from the settings,
/// whose writing replaces the rules by level.
pub async fn write_approval(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let Some(is_required) = body.get("requireApproval").and_then(Value::as_bool) else {
        let why = t("api.absence_approval_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let guild_id = member.guild_id.as_str();

    let transaction = db.begin().await?;
    let mut metadata = saved_metadata(&transaction, guild_id).await?;
    metadata["requireApproval"] = json!(is_required);
    let row = settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        feature_key: Set(super::ABSENCES.to_string()),
        feature_name: Set(SECTION_NAME.to_string()),
        metadata: Set(Some(metadata)),
        ..Default::default()
    };
    let key = [settings::Column::GuildId, settings::Column::FeatureKey];
    create_or_change(&transaction, row, &key).await?;
    transaction.commit().await?;

    let state = if is_required {
        "activé"
    } else {
        "désactivé"
    };
    let action = format!("Validation des absences {state}e");
    let details = format!("Réglage « absences à valider » : {state}");
    note(db, &member, &action, &details).await;
    told(&engine, guild_id).await;
    Ok(Json(json!({ "requireApproval": is_required })).into_response())
}

/// The section's line on the server.
fn settings_of(guild_id: &str) -> Select<settings::Entity> {
    settings::Entity::find()
        .filter(settings::Column::GuildId.eq(guild_id))
        .filter(settings::Column::FeatureKey.eq(super::ABSENCES))
}
