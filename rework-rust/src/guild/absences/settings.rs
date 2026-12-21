//! `/api/dashboard/guilds/{guild_id}/absences/config`: where the absences are
//! announced, and which levels of the staff manage them.
use runique::{prelude::*, translation::t};
use sea_orm::TransactionTrait;
use serde_json::{Value, json};

use super::{Doing, enter, rows, told};
use crate::{
    common::{
        db::{now, set_if_present},
        request::JsonBody,
        response::Failure,
    },
    entities::{
        dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
        dashboard_role_access as level_rule, notification_target as target,
    },
    guild::access::Own,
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
    let Some(saved) = saved(db, &member.guild_id).await? else {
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
    let mut config = rows::settings(&saved);
    config["roleAccess"] = level_rules.iter().map(rows::level_rule).collect();
    config["roleAccessByRole"] = role_rules.iter().map(rows::role_rule).collect();
    config["notificationTargets"] = targets.iter().map(rows::notification_target).collect();
    Ok(Json(json!({ "config": config })).into_response())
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
pub async fn write(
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
    let existing = saved(&transaction, guild_id).await?;
    let mut metadata = existing
        .as_ref()
        .and_then(|saved| saved.metadata.clone())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if let Some(address) = sent.webhook_url {
        metadata["webhookUrl"] = json!(address);
    }
    let changes = settings::ActiveModel {
        feature_name: Set(SECTION_NAME.to_string()),
        channel_id: set_if_present(sent.channel_id.map(|id| Some(id.to_string()))),
        notification_role_id: set_if_present(
            sent.notification_role_id.map(|id| Some(id.to_string())),
        ),
        notify_via_discord_channel: set_if_present(sent.notifies_in_channel),
        metadata: Set(Some(metadata)),
        ..Default::default()
    };
    let feature_id = match existing {
        Some(saved) => {
            let id = saved.id.clone();
            settings::ActiveModel {
                id: Set(saved.id),
                ..changes
            }
            .update(&transaction)
            .await?;
            id
        }
        None => {
            let created = settings::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                feature_key: Set(super::ABSENCES.to_string()),
                ..changes
            };
            created.insert(&transaction).await?.id
        }
    };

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

/// The section's line on the server.
async fn saved<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<Option<settings::Model>, DbErr> {
    settings::Entity::find()
        .filter(settings::Column::GuildId.eq(guild_id))
        .filter(settings::Column::FeatureKey.eq(super::ABSENCES))
        .one(db)
        .await
}
