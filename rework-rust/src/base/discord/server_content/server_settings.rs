//! How Discord itself protects a server, changed.
use reqwest::Method;
use runique::prelude::{NaiveDateTime, Serialize};

use crate::{
    DiscordError,
    requests::{api::change, checked_id},
};
use base_writing::format::IsoDate;

/// The settings of a server the bot changes, under Discord's numbers; what isn't
/// said stays.
#[derive(Clone, Default, Serialize)]
pub struct ServerSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verification_level: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explicit_content_filter: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_message_notifications: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules_channel_id: Option<String>,
}

pub async fn edit(
    guild_id: &str,
    settings: &ServerSettings,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = format!("/guilds/{}", checked_id(guild_id)?);
    change(Method::PATCH, &path, settings, reason).await?;
    Ok(())
}

/// Turns off the widget, which shows who is online and an invitation to anybody.
pub async fn disable_widget(guild_id: &str, reason: &str) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Widget {
        enabled: bool,
        channel_id: Option<String>,
    }

    let path = format!("/guilds/{}/widget", checked_id(guild_id)?);
    let off = Widget {
        enabled: false,
        channel_id: None,
    };
    change(Method::PATCH, &path, &off, reason).await?;
    Ok(())
}

/// Closes the server to newcomers, and its members to private messages from
/// each other, until these dates, a day ahead at the most; `None` opens again.
pub async fn close_for_incident(
    guild_id: &str,
    invitations_until: Option<NaiveDateTime>,
    messages_until: Option<NaiveDateTime>,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Closed {
        invites_disabled_until: Option<IsoDate>,
        dms_disabled_until: Option<IsoDate>,
    }

    let path = format!("/guilds/{}/incident-actions", checked_id(guild_id)?);
    let closed = Closed {
        invites_disabled_until: invitations_until.map(IsoDate),
        dms_disabled_until: messages_until.map(IsoDate),
    };
    change(Method::PUT, &path, &closed, "").await?;
    Ok(())
}
