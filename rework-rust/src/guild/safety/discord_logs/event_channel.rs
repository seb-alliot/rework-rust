//! Where the bot publishes an event of the journals on Discord.
// Bot: logDispatch.ts, `resolveEventLogChannel`; logEvents/index.ts, `routeLogEvent`.
use runique::prelude::*;

use crate::{formulaires::is_usually_published, publication_settings};
use base_discord::{
    requests::messages::{Message, post},
    server_content::server,
};
use base_web::response::Failure;
use entities_servers::guild_log_event_config as event_setting;

/// The channel of the event `kind`, `None` when the server doesn't publish it or has
/// nowhere to. `of_module` is the channel the module itself chose: it wins while it
/// still exists.
pub async fn channel_for(
    db: &ADb,
    guild_id: &str,
    kind: &str,
    of_module: Option<&str>,
) -> Result<Option<String>, Failure> {
    channel_or(db, guild_id, kind, of_module, None).await
}

/// [`channel_for`], with a last resort after the journal of the server.
pub async fn channel_or(
    db: &ADb,
    guild_id: &str,
    kind: &str,
    of_module: Option<&str>,
    last_resort: Option<&str>,
) -> Result<Option<String>, Failure> {
    let (is_published, own) = setting_of(db, guild_id, kind).await?;
    if !is_published {
        return Ok(None);
    }
    let (saved, places) = tokio::try_join!(
        publication_settings::saved(db, guild_id),
        publication_settings::places(db, guild_id),
    )?;
    let of_family = saved.category_channels.get(family_of(kind)).cloned();
    let server = server::server(guild_id).await?;
    let exists = |id: &str| {
        let server = (*server).as_ref();
        server.is_some_and(|server| server.channel(id).is_some())
    };
    if let Some(chosen) = of_module.filter(|id| exists(id)) {
        return Ok(Some(chosen.to_string()));
    }
    let routed = [
        own,
        of_family,
        places.usual,
        last_resort.map(str::to_string),
    ];
    let routed = routed.into_iter().flatten().find(|id| !id.is_empty());
    Ok(routed.filter(|id| exists(id)))
}

/// Publishes `message` for the event `kind`; a journal out of reach is only logged.
pub async fn publish(
    db: &ADb,
    guild_id: &str,
    kind: &str,
    of_module: Option<&str>,
    message: Message,
) {
    let published = async {
        if let Some(channel_id) = channel_for(db, guild_id, kind, of_module).await? {
            post(&channel_id, &message).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = published.await {
        tracing::warn!(?error, guild_id, kind, "journal Discord non publié");
    }
}

/// Whether the server publishes the event `kind`, and the channel it chose for it alone.
pub(crate) async fn setting_of(
    db: &ADb,
    guild_id: &str,
    kind: &str,
) -> Result<(bool, Option<String>), DbErr> {
    let setting: Option<(bool, Option<String>)> =
        search!(event_setting::Entity => GuildId eq guild_id, EventType eq kind)
            .into_select()
            .select_only()
            .columns([
                event_setting::Column::Enabled,
                event_setting::Column::ChannelId,
            ])
            .into_tuple()
            .one(db)
            .await?;
    Ok(setting.unwrap_or_else(|| (is_usually_published(kind), None)))
}

/// The family of an event, which may have a channel of its own.
pub(crate) fn family_of(kind: &str) -> &'static str {
    match kind {
        "channel_lifecycle" | "webhook_update" => "channels",
        "role_lifecycle" | "role_reorder" => "roles",
        "server_update"
        | "integration_update"
        | "bot_update"
        | "automod_rule_update"
        | "scheduled_event"
        | "scheduled_event_user" => "server",
        "emoji_update" | "sticker_update" | "soundboard_update" | "reaction_update" => "emojis",
        "stage_update" => "voice",
        "vision_blocked" | "aegis_alert" => "automod",
        "verification_warn_threshold" => "accounts",
        _ => match kind.split('_').next() {
            Some("message") => "messages",
            Some("member") => "members",
            Some("moderation") => "moderation",
            Some("voice") => "voice",
            Some("automod") => "automod",
            Some("security") => "security",
            Some("alt") => "accounts",
            _ => "",
        },
    }
}
