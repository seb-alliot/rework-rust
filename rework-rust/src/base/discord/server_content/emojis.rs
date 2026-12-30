//! The bot's own emojis, written `:ktb_check:` or `<:ktb_check:id>` in a text.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

use runique::prelude::{Deserialize, Serialize, serde_json, tokio, tracing};

use crate::{
    DiscordError,
    requests::{api::as_bot, recent::Recent},
};
use base_settings::SETTINGS;

/// The bot itself only reads its emojis when it starts.
const TTL: Duration = Duration::from_secs(3600);
const STALE: Duration = Duration::from_secs(24 * 3600);
/// Past it, the texts are shown with plain emojis.
const PATIENCE: Duration = Duration::from_secs(3);

/// An emoji of the bot (`EMOJI_NAME_MAP` and `UNICODE_FALLBACKS` of `emojis.ts`).
#[derive(Deserialize)]
struct BotEmoji {
    key: String,
    /// Its name on Discord.
    name: String,
    /// The plain emoji standing for it.
    glyph: String,
}

static BOT_EMOJIS: LazyLock<Vec<BotEmoji>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("bot_emojis.json")).expect("bot_emojis.json is valid")
});

/// The emojis on the bot's application, by name, as a message writes them.
static UPLOADED: LazyLock<Recent<HashMap<String, String>>> =
    LazyLock::new(|| Recent::new(TTL, STALE));

/// An emoji the bot has on Discord.
pub struct OnDiscord {
    pub key: &'static str,
    pub name: &'static str,
    /// As a message writes it.
    pub written: String,
    pub glyph: &'static str,
}

/// The emojis the bot has on Discord, none when it doesn't answer.
pub async fn on_discord() -> Vec<OnDiscord> {
    let Some(uploaded) = uploaded().await else {
        return Vec::new();
    };
    let emojis = BOT_EMOJIS.iter().filter_map(|emoji| {
        Some(OnDiscord {
            key: &emoji.key,
            name: &emoji.name,
            written: uploaded.get(&emoji.name)?.clone(),
            glyph: &emoji.glyph,
        })
    });
    emojis.collect()
}

async fn uploaded() -> Option<Arc<HashMap<String, String>>> {
    match tokio::time::timeout(PATIENCE, UPLOADED.get("", false, ask())).await {
        Ok(Ok(uploaded)) => Some(uploaded),
        Ok(Err(error)) => {
            tracing::warn!(%error, "emojis du bot illisibles");
            None
        }
        Err(_) => {
            tracing::warn!("emojis du bot trop longs à lire");
            None
        }
    }
}

/// The bot's emojis by each of their two names.
static NAMED: LazyLock<HashMap<&'static str, &'static BotEmoji>> = LazyLock::new(|| {
    let names = BOT_EMOJIS
        .iter()
        .flat_map(|emoji| [(emoji.key.as_str(), emoji), (emoji.name.as_str(), emoji)]);
    names.collect()
});

/// What each name of the bot's emojis is replaced with: what is on Discord, when
/// it was asked, else a plain emoji.
pub struct Emojis(Option<Arc<HashMap<String, String>>>);

impl Emojis {
    /// As Discord shows them, a plain one for those it doesn't have.
    pub async fn of_discord() -> Self {
        Self(uploaded().await)
    }

    /// Plain emojis, which a page shows without asking Discord.
    pub fn plain() -> Self {
        Self(None)
    }

    /// What `name` is replaced with, `None` when it isn't one of the bot's.
    fn shown(&self, name: &str) -> Option<&str> {
        let emoji = NAMED.get(name)?;
        let uploaded = self.0.as_ref().and_then(|all| all.get(&emoji.name));
        Some(uploaded.unwrap_or(&emoji.glyph))
    }

    /// `text` with the bot's emojis; the names it doesn't know stay.
    pub fn draw(&self, text: &str) -> String {
        self.replace(text, |drawn, _, written| drawn.push_str(written))
    }

    /// The same, a server's own emoji leaving only its name.
    pub fn draw_plain(&self, text: &str) -> String {
        self.replace(text, |drawn, name, _| {
            drawn.push(':');
            drawn.push_str(name);
            drawn.push(':');
        })
    }

    fn replace(&self, text: &str, unknown: impl Fn(&mut String, &str, &str)) -> String {
        let mut drawn = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find(['<', ':']) {
            drawn.push_str(&rest[..start]);
            let tag = &rest[start..];
            let length = match custom_emoji(tag).or_else(|| shortcode(tag)) {
                Some((name, length)) => {
                    match self.shown(name) {
                        Some(emoji) => drawn.push_str(emoji),
                        None => unknown(&mut drawn, name, &tag[..length]),
                    }
                    length
                }
                None => {
                    drawn.push_str(&tag[..1]);
                    1
                }
            };
            rest = &tag[length..];
        }
        drawn.push_str(rest);
        drawn
    }
}

/// An emoji as a button or a menu takes it.
#[derive(Clone, Serialize)]
pub struct PartialEmoji {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    name: String,
    animated: bool,
}

impl PartialEmoji {
    /// `text` as a message writes it: `<:name:id>`, its brackets left out or not, or a
    /// plain emoji.
    pub fn written(text: &str) -> Option<Self> {
        let text = text.trim();
        let bracketed = if text.starts_with("a:") {
            format!("<{text}>")
        } else {
            format!("<:{text}>")
        };
        let text = match custom_emoji(&bracketed) {
            Some(_) => bracketed.as_str(),
            None => text,
        };
        let Some((name, length)) = custom_emoji(text) else {
            return (!text.is_empty()).then(|| Self {
                id: None,
                name: text.to_owned(),
                animated: false,
            });
        };
        let (_, id) = text[..length - 1].rsplit_once(':')?;
        Some(Self {
            id: Some(id.to_owned()),
            name: name.to_owned(),
            animated: text.starts_with("<a:"),
        })
    }

    /// As an address names it.
    pub(crate) fn in_address(&self) -> String {
        match &self.id {
            Some(id) => runique::urlencoding::encode(&format!("{}:{id}", self.name)).into_owned(),
            None => runique::urlencoding::encode(&self.name).into_owned(),
        }
    }
}

/// The name and the length of the `<:name:id>` or `<a:name:id>` `text` starts with.
pub(crate) fn custom_emoji(text: &str) -> Option<(&str, usize)> {
    let named = text
        .strip_prefix("<a:")
        .or_else(|| text.strip_prefix("<:"))?;
    let (name, rest) = named.split_once(':')?;
    let (id, after) = rest.split_once('>')?;
    let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    (is_name(name) && is_id).then_some((name, text.len() - after.len()))
}

/// The name and the length of the `:name:` `text` starts with.
fn shortcode(text: &str) -> Option<(&str, usize)> {
    let (name, after) = text.strip_prefix(':')?.split_once(':')?;
    is_name(name).then_some((name, text.len() - after.len()))
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

async fn ask() -> Result<HashMap<String, String>, DiscordError> {
    #[derive(Deserialize)]
    struct Uploaded {
        items: Vec<Emoji>,
    }
    #[derive(Deserialize)]
    struct Emoji {
        id: String,
        name: String,
        #[serde(default)]
        animated: bool,
    }

    let path = format!("/applications/{}/emojis", SETTINGS.discord_client_id);
    let uploaded = as_bot::<Uploaded>(&path).await?;
    Ok(uploaded
        .items
        .into_iter()
        .map(|Emoji { id, name, animated }| {
            let mark = if animated { "a" } else { "" };
            let written = format!("<{mark}:{name}:{id}>");
            (name, written)
        })
        .collect())
}
