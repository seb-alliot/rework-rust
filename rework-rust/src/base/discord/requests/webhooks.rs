//! The webhooks of a channel: the bot writes there under another name.
use std::sync::LazyLock;

use reqwest::{Method, Url};
use runique::prelude::{
    Deserialize, Regex, Serialize,
    serde_json::{self, Value},
};

use super::{
    api::{
        as_bot, change, change_by_secret, change_by_secret_with_files, read, remove as remove_at,
        remove_by_secret,
    },
    attached_files::Form,
    checked_id,
    messages::{Message, converted, unwritable},
};
use crate::{
    DiscordError, Refusal,
    server_content::{
        emojis::Emojis,
        server::{User, bot_id},
    },
};
use base_writing::sent_values::cut_text;

/// Discord refuses a longer name.
const LONGEST_NAME: usize = 80;
/// Discord doesn't know the webhook any more: somebody removed it.
pub const UNKNOWN_WEBHOOK: u32 = 10015;

/// Discord refuses a webhook that has them in its name.
static REFUSED_NAMES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)discord|clyde").expect("the pattern is valid"));

/// The name of a member as Discord lets a webhook write under it.
pub fn accepted_name(shown: &str) -> String {
    let name = REFUSED_NAMES.replace_all(shown, "").replace("```", "");
    match cut_text(name.trim(), LONGEST_NAME) {
        "" => "Membre".to_owned(),
        name => name.to_owned(),
    }
}

/// What writes through a webhook: whoever holds it can, so it has no `Debug`
/// and never goes in a log.
#[derive(Clone)]
pub struct WebhookKey {
    id: String,
    token: String,
}

impl WebhookKey {
    /// `None` when one of them can't be a webhook's.
    pub fn new(id: &str, token: &str) -> Option<Self> {
        let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
        let is_token = !token.is_empty() && token.bytes().all(is_plain);
        (is_token && checked_id(id).is_ok()).then(|| Self {
            id: id.to_owned(),
            token: token.to_owned(),
        })
    }

    /// The one of `https://discord.com/api/webhooks/{id}/{token}`, as Discord gives it to
    /// copy; `None` for any other address.
    pub fn of_address(address: &str) -> Option<Self> {
        let address = Url::parse(address.trim()).ok()?;
        let host = address.host_str()?;
        let is_discord = ["discord.com", "discordapp.com"].iter().any(|domain| {
            host.strip_suffix(domain)
                .is_some_and(|before| before.is_empty() || before.ends_with('.'))
        });
        if address.scheme() != "https" || !is_discord {
            return None;
        }
        let mut parts = address
            .path_segments()?
            .skip_while(|part| *part != "webhooks");
        Self::new(parts.nth(1)?, parts.next()?)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// To be sealed before it is saved.
    pub fn token(&self) -> &str {
        &self.token
    }

    fn path(&self) -> String {
        format!("/webhooks/{}/{}", self.id, self.token)
    }
}

#[derive(Deserialize)]
pub struct Webhook {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    /// Who made it.
    #[serde(default)]
    pub user: Option<User>,
    /// Given for the bot's own ones only.
    token: Option<String>,
}

impl Webhook {
    /// `None` for a webhook the bot can't write through.
    pub fn key(&self) -> Option<WebhookKey> {
        WebhookKey::new(&self.id, self.token.as_deref()?)
    }

    pub fn is_made_by(&self, user_id: &str) -> bool {
        self.user.as_ref().is_some_and(|user| user.id == user_id)
    }
}

/// How a message sent through a webhook shows.
#[derive(Clone, Copy, Default)]
pub struct Appearance<'a> {
    pub name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
    /// The thread of the webhook's channel it goes to.
    pub thread_id: Option<&'a str>,
    /// Opens a post under this title, in a forum.
    pub new_post: Option<&'a str>,
    /// The tag of that post, by identifier: some forums refuse one without.
    pub tag: Option<&'a str>,
    /// Leaves the embeds as they are: the bot does for a ticket answered under
    /// a name, and for one brought back.
    pub keeps_embeds: bool,
}

pub async fn of_channel(channel_id: &str) -> Result<Vec<Webhook>, DiscordError> {
    as_bot(&webhooks_of(channel_id)?).await
}

pub async fn create(channel_id: &str, name: &str, reason: &str) -> Result<Webhook, DiscordError> {
    #[derive(Serialize)]
    struct NewWebhook<'a> {
        name: &'a str,
    }

    let path = webhooks_of(channel_id)?;
    read(change(Method::POST, &path, &NewWebhook { name }, reason).await?).await
}

/// The webhook the bot made in the channel under this `name`, made now when there
/// is none it can write through.
pub async fn own(channel_id: &str, name: &str, reason: &str) -> Result<Webhook, DiscordError> {
    let own = made_by_bot(channel_id).await?.into_iter();
    let mut named = own.filter(|webhook| webhook.name.as_deref() == Some(name));
    match named.find(|webhook| webhook.key().is_some()) {
        Some(webhook) => Ok(webhook),
        None => create(channel_id, name, reason).await,
    }
}

/// Those of the channel the bot made, under any name.
pub async fn made_by_bot(channel_id: &str) -> Result<Vec<Webhook>, DiscordError> {
    let bot_id = bot_id().await?;
    let mut webhooks = of_channel(channel_id).await?;
    webhooks.retain(|webhook| webhook.is_made_by(&bot_id));
    Ok(webhooks)
}

/// What Discord says of a message sent through a webhook. In a forum, the
/// channel is the post just opened.
#[derive(Deserialize)]
pub struct Written {
    pub id: String,
    pub channel_id: String,
    /// What Discord kept of the text: it takes away the emojis refused in the channel.
    #[serde(default)]
    pub content: String,
}

pub async fn send(
    webhook: &WebhookKey,
    message: &Message,
    shown: Appearance<'_>,
) -> Result<Written, Refusal> {
    let written = dressed(message.written()?, shown).await?;
    let path = sending_path(webhook, shown)?;
    let answer = if message.files.is_empty() {
        change_by_secret(Method::POST, &path, &written).await?
    } else {
        let written = serde_json::to_vec(&written).map_err(unwritable)?;
        let form = Form::of_message(&written, &message.files);
        change_by_secret_with_files(Method::POST, &path, form).await?
    };
    Ok(read(answer).await?)
}

/// [`send`] for a message already as Discord takes one: the staff wrote its
/// parts, or it was saved so.
pub async fn send_written(
    webhook: &WebhookKey,
    message: Value,
    shown: Appearance<'_>,
) -> Result<Written, Refusal> {
    let written = dressed(message, shown).await?;
    let path = sending_path(webhook, shown)?;
    Ok(read(change_by_secret(Method::POST, &path, &written).await?).await?)
}

/// `written` with the name and the picture it shows under.
async fn dressed(mut written: Value, shown: Appearance<'_>) -> Result<Value, DiscordError> {
    if !shown.keeps_embeds {
        written = converted(written, &Emojis::of_discord().await)?;
    }
    if let Value::Object(written) = &mut written {
        if let Some(tag) = shown.tag {
            written.insert("applied_tags".to_owned(), Value::from(vec![tag]));
        }
        let name = shown.name.map(|name| cut_text(name, LONGEST_NAME));
        let said = [
            ("username", name),
            ("avatar_url", shown.avatar_url),
            ("thread_name", shown.new_post),
        ];
        for (key, value) in said {
            if let Some(value) = value {
                written.insert(key.to_owned(), Value::from(value));
            }
        }
    }
    Ok(written)
}

fn sending_path(webhook: &WebhookKey, shown: Appearance<'_>) -> Result<String, DiscordError> {
    let thread = in_thread(shown.thread_id, '&')?;
    Ok(format!(
        "{}?wait=true&with_components=true{thread}",
        webhook.path()
    ))
}

/// Writes `message` over one the webhook sent. What it doesn't say stays, its files too.
pub async fn edit_message(
    webhook: &WebhookKey,
    message_id: &str,
    message: &Message,
) -> Result<(), Refusal> {
    let written = dressed(message.written()?, Appearance::default()).await?;
    let message_id = checked_id(message_id)?;
    let path = format!(
        "{}/messages/{message_id}?with_components=true",
        webhook.path()
    );
    change_by_secret(Method::PATCH, &path, &written).await?;
    Ok(())
}

/// Removes a message the webhook sent; one already gone is no failure.
pub async fn remove_message(
    webhook: &WebhookKey,
    message_id: &str,
    thread_id: Option<&str>,
) -> Result<(), DiscordError> {
    let message_id = checked_id(message_id)?;
    let thread = in_thread(thread_id, '?')?;
    let path = format!("{}/messages/{message_id}{thread}", webhook.path());
    match remove_by_secret(&path, "").await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Removes the webhook with its own key, without any right on the channel; one
/// already gone is no failure.
pub async fn remove(webhook: &WebhookKey, reason: &str) -> Result<(), DiscordError> {
    match remove_by_secret(&webhook.path(), reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error),
    }
}

/// [`remove`], for a webhook whose key is lost.
pub async fn remove_as_bot(webhook_id: &str, reason: &str) -> Result<(), DiscordError> {
    remove_at(&format!("/webhooks/{}", checked_id(webhook_id)?), reason).await
}

fn webhooks_of(channel_id: &str) -> Result<String, DiscordError> {
    Ok(format!("/channels/{}/webhooks", checked_id(channel_id)?))
}

fn in_thread(thread_id: Option<&str>, before: char) -> Result<String, DiscordError> {
    match thread_id {
        Some(id) => Ok(format!("{before}thread_id={}", checked_id(id)?)),
        None => Ok(String::new()),
    }
}
