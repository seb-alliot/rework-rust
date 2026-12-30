//! `/api/dashboard/guilds/{guild_id}/channel-health/alerts/{alert_id}/resolve`: what is
//! done about a suggestion, followed or left aside.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{
    channel_health::{Doing, enter},
    moved_channels::{put_away, split},
};
use base_database::db::{now, set_if_present};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_channels::channel_health_alert::{
    self as alert, ChannelHealthAlertStatus as Status, ChannelHealthAlertType as Suggested,
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

#[derive(Deserialize)]
pub struct AlertInPath {
    alert_id: String,
}

/// `{ action, note? }`, `APPLIED` or `DISMISSED`
pub async fn resolve(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AlertInPath { alert_id }): Path<AlertInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let note = body["note"].as_str();
    match body["action"].as_str() {
        Some("APPLIED") => apply(&engine, &member, &alert_id, note).await?,
        Some("DISMISSED") => dismiss(&engine, &member, &alert_id, note).await?,
        _ => {
            let why = t("api.channel_health_action_invalid");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

fn not_found() -> Failure {
    let why = t("api.channel_health_alert_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

/// What `member` decided of an alert.
fn decided(status: Status, member: &InGuild, note: Option<&str>) -> alert::ActiveModel {
    alert::ActiveModel {
        status: Set(status),
        resolved_by: Set(Some(member.session.user_id.clone())),
        resolved_at: Set(Some(now())),
        resolved_note: set_if_present(note.map(|note| Some(note.to_string()))),
        updated_at: Set(now()),
        ..Default::default()
    }
}

async fn dismiss(
    engine: &AEngine,
    member: &InGuild,
    alert_id: &str,
    note: Option<&str>,
) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let written = alert::Entity::update_many()
        .set(decided(Status::Dismissed, member, note))
        .filter(alert::Column::Id.eq(alert_id))
        .filter(alert::Column::GuildId.eq(data_id))
        .exec(&engine.db)
        .await?;
    if written.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

/// Splits or archives the channel as the alert suggests. The alert is taken first, so
/// that it isn't done twice; it waits again when it couldn't be done.
pub async fn apply(
    engine: &AEngine,
    member: &InGuild,
    alert_id: &str,
    note: Option<&str>,
) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let found = search!(alert::Entity => Id eq alert_id, GuildId eq data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    let of_alert = || alert::Entity::update_many().filter(alert::Column::Id.eq(alert_id));
    let taken = of_alert()
        .set(decided(Status::Applied, member, note))
        .filter(alert::Column::Status.eq(Status::Pending))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        let why = t("api.channel_health_alert_settled");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let done = match found.kind {
        Suggested::ArchiveSuggested => put_away(engine, guild_id, &found.channel_id)
            .await
            .map(|()| None),
        Suggested::SplitSuggested => split(engine, guild_id, &found.channel_id).await.map(Some),
        _ => Ok(None),
    };
    let result = match done {
        Ok(result) => result,
        Err(why) => {
            tracing::error!(guild_id, alert_id, ?why, "alerte de salon non appliquée");
            let waiting = alert::ActiveModel {
                status: Set(Status::Pending),
                resolved_by: Set(None),
                resolved_at: Set(None),
                resolved_note: Set(None),
                updated_at: Set(now()),
                ..Default::default()
            };
            of_alert().set(waiting).exec(db).await?;
            forget_server_at_once(engine, guild_id).await;
            let why = t("api.channel_health_alert_not_applied");
            return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
        }
    };
    if let Some(channel_id) = result {
        let made = alert::ActiveModel {
            result_channel_id: Set(Some(channel_id)),
            ..Default::default()
        };
        of_alert().set(made).exec(db).await?;
    }
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}
