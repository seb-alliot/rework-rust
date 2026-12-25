//! A repository or an author of Hugging Face, and where its news go:
//! `POST /dashboard/{guild_id}/social-networks/huggingface/follows/save` and
//! `POST /api/dashboard/guilds/{guild_id}/social-follows/huggingface`. One already followed
//! is written by `guild::social_follows::hugging_face_changes`, a new one by the bot.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use base::common::web::{
    response::Failure,
    sent_values::{cut_text, text},
};
use entities_channels::hugging_face_follow::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Words, WordsOrNull},
    describe,
};

const LONGEST_MESSAGE: usize = 500;

const MODEL: &str = "MODEL";
const DATASET: &str = "DATASET";
const SPACE: &str = "SPACE";
const AUTHOR: &str = "AUTHOR";

static HUB_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)huggingface\.co/(?:(datasets|spaces)/)?([^?#\s]+)"));
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$"));
static ROLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:<@&([0-9]{5,})>|([0-9]{5,}))$"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the follows are valid")
}

#[form(schema = hugging_face_follow, fields = [kind, target, discord_channel_id, mention, message])]
pub struct HuggingFaceFollow;

impl PageForm for HuggingFaceFollow {
    const NAME: &'static str = "follow";
    const FIELDS: &'static [Field] = &[
        ("kind", Words),
        ("target", Words),
        // One left empty is the bot's own choice.
        ("discordChannelId", WordsOrNull),
        ("mention", WordsOrNull),
        ("message", WordsOrNull),
    ];
}

impl RuniqueForm for HuggingFaceFollow {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// What is followed: its kind, and `owner/name` or the name of an author. The
/// kind an address of the Hub tells wins over the one chosen.
fn followed_in(sent: &Value) -> Option<(&'static str, String)> {
    let chosen = sent.get("kind").and_then(Value::as_str)?;
    let mut kind = [MODEL, DATASET, SPACE, AUTHOR]
        .into_iter()
        .find(|kind| *kind == chosen)?;
    let mut target = text(sent.get("target")).to_string();
    let address = HUB_ADDRESS.captures(&target).map(|found| {
        let section = found.get(1).map(|name| name.as_str().to_ascii_lowercase());
        // The pages of a repository, `/tree/main`, only keep `owner/name`.
        let parts: Vec<&str> = found[2].split('/').take(2).collect();
        (section, parts.join("/"))
    });
    if let Some((section, path)) = address {
        kind = match section.as_deref() {
            Some("datasets") => DATASET,
            Some(_) => SPACE,
            None if path.contains('/') => MODEL,
            None => AUTHOR,
        };
        target = path;
    }
    let target = target.strip_prefix('@').unwrap_or(&target);
    let target = target.trim_end_matches('/');
    let names: Vec<&str> = target.split('/').collect();
    let expected = if kind == AUTHOR { 1 } else { 2 };
    let is_valid = names.len() == expected && names.iter().all(|name| NAME.is_match(name));
    is_valid.then(|| (kind, target.to_string()))
}

/// A text that may be left out; an empty one counts as such.
fn optional<'a>(sent: &'a Value, name: &str) -> Result<Option<&'a str>, Failure> {
    match sent.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_str()).filter(|text| !text.is_empty())),
        Some(_) => Err(bad_request("api.payload_invalid")),
    }
}

/// Who an alert notifies, as Discord reads it: everyone, those online, or a
/// role. Anything else would notify nobody, and isn't kept.
fn mention_in(sent: &str) -> Option<String> {
    let sent = sent.trim();
    if matches!(sent, "@everyone" | "@here") {
        return Some(sent.to_string());
    }
    let role = ROLE.captures(sent)?;
    let role_id = role.get(1).or_else(|| role.get(2))?;
    Some(format!("<@&{}>", role_id.as_str()))
}

impl HuggingFaceFollow {
    /// The kind and the name of what `sent` follows.
    pub fn target_in(sent: &Value) -> Result<(&'static str, String), Failure> {
        followed_in(sent).ok_or_else(|| bad_request("api.hugging_face_target_invalid"))
    }

    /// Where the alerts `sent` go, who they notify and what they say.
    pub fn alerts_in(sent: &Value) -> Result<ActiveModel, Failure> {
        let message = optional(sent, "message")?.map(str::trim);
        let message = message.filter(|message| !message.is_empty());
        Ok(ActiveModel {
            discord_channel_id: Set(optional(sent, "discordChannelId")?.map(str::to_string)),
            mention: Set(optional(sent, "mention")?.and_then(mention_in)),
            message: Set(message.map(|message| cut_text(message, LONGEST_MESSAGE).to_string())),
            ..Default::default()
        })
    }
}
