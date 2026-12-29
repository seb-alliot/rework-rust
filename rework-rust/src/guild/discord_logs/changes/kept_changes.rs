//! `PATCH /audit-events/config`: which changes of the server are kept, and for how long.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::refused;
use crate::LOGS;
use base_bot::told::after_write::{KEPT_CHANGES, tell_bot};
use base_database::{
    db::{create_or_change, set_if_present},
    whole_row::whole_row,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_measures::audit_logger_config::{ActiveModel, Column, Model};
use guild_core::{
    access::InGuild,
    features::sections::{Sections, admins_only},
    journal,
};

const MOST_DAYS: f64 = 3650.0;
const MOST_IGNORED: usize = 200;

pub async fn send(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let saved = save(&engine.db, &member, &sent).await?;
    Ok(Json(json!({ "config": whole_row(&saved) })).into_response())
}

/// Saves the settings sent; the others stay.
pub async fn save(db: &ADb, member: &InGuild, sent: &Value) -> Result<Model, Failure> {
    let guild_id = member.guild_id.as_str();
    Sections::of(db, member, LOGS).await?;
    if !member.access.can_manage_settings() {
        return Err(admins_only());
    }
    if !sent.is_object() {
        return Err(refused("api.body_missing"));
    }
    let switch = |name: &str| set_if_present(sent.get(name).and_then(Value::as_bool));
    let days = number(sent.get("retentionDays").filter(|days| days.is_number()));
    let ignored = |name: &str| set_if_present(sent.get(name).and_then(identifiers).map(Some));
    let changes = ActiveModel {
        enabled: switch("enabled"),
        retention_days: set_if_present(days.map(|days| days.trunc().clamp(0.0, MOST_DAYS) as i32)),
        capture_messages: switch("captureMessages"),
        capture_members: switch("captureMembers"),
        capture_roles: switch("captureRoles"),
        capture_channels: switch("captureChannels"),
        ignored_channel_ids: ignored("ignoredChannelIds"),
        ignored_user_ids: ignored("ignoredUserIds"),
        ..Default::default()
    };
    if !changes.is_changed() {
        return Err(refused("api.nothing_to_update"));
    }
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..changes
    };
    let saved = create_or_change(db, row, &[Column::GuildId]).await?;

    tell_bot(guild_id, KEPT_CHANGES);
    let details = format!(
        "Actif: {}, rétention: {} jour(s).",
        saved.enabled, saved.retention_days
    );
    let action = "Mise à jour Audit structurel";
    journal::note_by_hand(db, member, "Audit Logger", action, &details).await;
    Ok(saved)
}

fn identifiers(sent: &Value) -> Option<Vec<String>> {
    let is_one =
        |id: &&str| (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    let ids = sent.as_array()?.iter().filter_map(Value::as_str);
    let ids = ids.filter(is_one).take(MOST_IGNORED);
    Some(ids.map(str::to_string).collect())
}
