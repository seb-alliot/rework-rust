//! A server the bot isn't in, as Discord shows it to anyone: when it is listed,
//! or when its widget is open.
use std::time::Duration;

use runique::prelude::{Arc, Deserialize, LazyLock};

use super::expressions::{Emoji, Sticker};
use crate::{
    DiscordError,
    requests::{
        api::as_bot,
        checked_id,
        recent::{Recent, STALE_TTL},
    },
};

const KEPT: Duration = Duration::from_secs(600);

static PREVIEWS: LazyLock<Recent<Option<Preview>>> = LazyLock::new(|| Recent::new(KEPT, STALE_TTL));

static WIDGETS: LazyLock<Recent<Option<OpenWidget>>> =
    LazyLock::new(|| Recent::new(KEPT, STALE_TTL));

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
    /// The hash of the picture behind its invitations.
    #[serde(default)]
    pub splash: Option<String>,
    /// The hash of its picture among the servers Discord lists.
    #[serde(default)]
    pub discovery_splash: Option<String>,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub emojis: Vec<Emoji>,
    #[serde(default)]
    pub stickers: Vec<Sticker>,
}

/// The same as `read`, as of a few minutes ago at most. A server the bot is in is
/// always shown, listed or not.
pub async fn recent(guild_id: &str) -> Result<Arc<Option<Preview>>, DiscordError> {
    PREVIEWS.get(guild_id, false, read(guild_id)).await
}

/// The same as `widget`, as of a few minutes ago at most.
pub async fn recent_widget(guild_id: &str) -> Result<Arc<Option<OpenWidget>>, DiscordError> {
    WIDGETS.get(guild_id, false, widget(guild_id)).await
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
