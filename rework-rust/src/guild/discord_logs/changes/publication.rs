//! `PUT /logs/settings`: how the journals look, where each family goes, and what the bot
//! remembers of the messages.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::{channel_sent, enter, refused_about, takes_journals};
use crate::{
    formulaires::FAMILIES,
    publication_settings::{FORMATS, MEMORY_HOURS, PublicationSettings, saved},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    journal, save as save_server,
};

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (changed, settings) = save(&engine, &member, &sent).await?;
    let mut answer = json!({ "ok": true, "changed": changed });
    if let Some(settings) = settings {
        answer["settings"] = json!(settings);
    }
    Ok(Json(answer).into_response())
}

/// Saves the settings sent, and gives how many there were with what is saved now.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<(usize, Option<PublicationSettings>), Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, member).await?;
    let mut changes = <guild::ActiveModel as Default>::default();
    let mut names: Vec<&str> = Vec::new();
    if let Some(format) = sent.get("format") {
        let known = FORMATS.into_iter().find(|known| format == known);
        let format = known.ok_or_else(|| Failure::wrong("api.log_format_unknown"))?;
        changes.log_format = Set(format.to_string());
        names.push("logFormat");
    }
    if let Some(copies) = sent.get("attachmentCopy") {
        let copies = copies.as_bool();
        let copies = copies.ok_or_else(|| Failure::wrong("api.log_copies_not_switch"))?;
        changes.log_attachment_copy = Set(copies);
        names.push("logAttachmentCopy");
    }
    if let Some(hours) = sent.get("messageCacheHours") {
        let known = MEMORY_HOURS.into_iter().find(|known| hours == known);
        let offered = MEMORY_HOURS.map(|hours| hours.to_string()).join(", ");
        let hours = known.ok_or_else(|| refused_about("api.log_memory_invalid", &offered))?;
        changes.log_message_cache_hours = Set(hours);
        names.push("logMessageCacheHours");
    }
    if let Some(channels) = sent.get("categoryChannels") {
        let channels = channels.as_object();
        let channels = channels.ok_or_else(|| Failure::wrong("api.log_families_malformed"))?;
        let before = saved(db, guild_id).await?.category_channels;
        let mut chosen = Map::new();
        for (family, channel) in channels {
            if !FAMILIES.contains(&family.as_str()) {
                return Err(refused_about("api.log_family_unknown", family));
            }
            // Without one, the family goes to the journal of the server.
            let Some(channel_id) = channel_sent(Some(channel)) else {
                continue;
            };
            if before.get(family) != Some(&channel_id)
                && !takes_journals(guild_id, &channel_id).await?
            {
                return Err(refused_about("api.log_family_channel_wrong", family));
            }
            chosen.insert(family.clone(), Value::String(channel_id));
        }
        changes.log_category_channels = Set(Value::Object(chosen));
        names.push("logCategoryChannels");
    }
    if names.is_empty() {
        return Ok((0, None));
    }

    save_server(db, guild_id, changes).await?;
    forget_server_at_once(engine, guild_id).await;
    let action = "Mise à jour des réglages des journaux";
    journal::note_by_hand(db, member, "Logs", action, &names.join(", ")).await;
    Ok((names.len(), Some(saved(db, guild_id).await?)))
}
