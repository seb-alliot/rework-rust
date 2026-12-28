//! The bots servers bring themselves, each with its own token: what Discord says
//! of them and what they do without being connected.
use reqwest::Method;
use runique::{
    prelude::{Deserialize, Serialize},
    serde::de::IgnoredAny,
};

use crate::{
    DiscordError, Refusal,
    requests::{
        api::{change_as, get, read, remove_as},
        checked_id,
        messages::Message,
    },
    server_content::server::User,
};

/// The token of another bot: whoever holds it is that bot, so it has no `Debug`
/// and never goes in a log.
pub struct BotToken(String);

impl BotToken {
    /// `None` for a text that can't be a token.
    pub fn new(token: &str) -> Option<Self> {
        let token = token.trim();
        let is_token = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_graphic());
        is_token.then(|| Self(format!("Bot {token}")))
    }
}

/// The account of the bot, refused (401) for a token Discord doesn't know.
pub async fn account(bot: &BotToken) -> Result<User, DiscordError> {
    get("/users/@me", &bot.0).await
}

pub async fn is_on_server(bot: &BotToken, guild_id: &str) -> Result<bool, DiscordError> {
    let path = format!("/guilds/{}", checked_id(guild_id)?);
    match get::<IgnoredAny>(&path, &bot.0).await {
        Ok(_) => Ok(true),
        Err(DiscordError::Refused(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Makes the bot leave the server; one already gone is no failure.
pub async fn leave_server(bot: &BotToken, guild_id: &str) -> Result<(), DiscordError> {
    let path = format!("/users/@me/guilds/{}", checked_id(guild_id)?);
    match remove_as(&path, &bot.0).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// What changes of the bot's account. Discord takes a new name twice an hour:
/// each part is sent alone, not to lose the others with it. Pictures are written
/// `data:image/png;base64,…`.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountChange<'a> {
    Username(&'a str),
    Avatar(&'a str),
    Banner(&'a str),
}

pub async fn change_account(bot: &BotToken, change: AccountChange<'_>) -> Result<(), Refusal> {
    change_as(Method::PATCH, "/users/@me", &change, &bot.0).await?;
    Ok(())
}

/// Changes what the bot says of itself on its profile.
pub async fn describe(bot: &BotToken, description: &str) -> Result<(), Refusal> {
    #[derive(Serialize)]
    struct Described<'a> {
        description: &'a str,
    }

    let described = Described { description };
    change_as(Method::PATCH, "/applications/@me", &described, &bot.0).await?;
    Ok(())
}

/// Writes in the server's own channel for news, else to its owner alone.
pub async fn tell_server(bot: &BotToken, guild_id: &str, text: &str) -> Result<(), Refusal> {
    #[derive(Deserialize)]
    struct Told {
        system_channel_id: Option<String>,
        owner_id: String,
    }

    #[derive(Serialize)]
    struct With<'a> {
        recipient_id: &'a str,
    }

    #[derive(Deserialize)]
    struct Conversation {
        id: String,
    }

    let path = format!("/guilds/{}", checked_id(guild_id)?);
    let server: Told = get(&path, &bot.0).await?;
    if let Some(channel_id) = &server.system_channel_id
        && post(bot, channel_id, text).await.is_ok()
    {
        return Ok(());
    }
    let with = With {
        recipient_id: &server.owner_id,
    };
    let opened = change_as(Method::POST, "/users/@me/channels", &with, &bot.0).await?;
    let conversation: Conversation = read(opened).await?;
    post(bot, &conversation.id, text).await
}

async fn post(bot: &BotToken, channel_id: &str, text: &str) -> Result<(), Refusal> {
    let path = format!("/channels/{}/messages", checked_id(channel_id)?);
    let message = Message::text(text).written()?;
    change_as(Method::POST, &path, &message, &bot.0).await?;
    Ok(())
}
