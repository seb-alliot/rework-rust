//! A server the bot isn't in, as Discord shows it to anyone: when it is listed,
//! or when its widget is open.
use runique::prelude::Deserialize;

use crate::{
    DiscordError,
    requests::{api::as_bot, checked_id},
};

#[derive(Deserialize)]
pub struct Preview {
    pub id: String,
    pub name: String,
    /// The hash of its icon, when it has one.
    pub icon: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(rename = "approximate_member_count", default)]
    pub member_count: Option<i64>,
    #[serde(rename = "approximate_presence_count", default)]
    pub presence_count: Option<i64>,
}

/// `None` for a server Discord doesn't list.
pub async fn read(guild_id: &str) -> Result<Option<Preview>, DiscordError> {
    match as_bot(&format!("/guilds/{}/preview", checked_id(guild_id)?)).await {
        Ok(preview) => Ok(Some(preview)),
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The widget a server opens to everyone.
#[derive(Deserialize)]
pub struct OpenWidget {
    pub name: String,
    /// An invitation, when the server gives one there.
    #[serde(default)]
    pub instant_invite: Option<String>,
    #[serde(default)]
    pub presence_count: Option<i64>,
}

/// `None` for a server whose widget is closed.
pub async fn widget(guild_id: &str) -> Result<Option<OpenWidget>, DiscordError> {
    let path = format!("/guilds/{}/widget.json", checked_id(guild_id)?);
    match as_bot(&path).await {
        Ok(widget) => Ok(Some(widget)),
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}
