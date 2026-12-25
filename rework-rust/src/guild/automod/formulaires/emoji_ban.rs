//! `POST /dashboard/{guild_id}/security/filters/emojis`: an emoji members may
//! not use, or another sanction for one already refused.
use runique::{
    prelude::{serde_json, *},
    translation::t,
};

use base::common::{
    web::sent_values::{cut_text, length},
    writing::format::is_discord_id,
};
use entities_protection::emoji_ban_rule;
use form_shared::leave_labels_to_page;

const UNICODE: &str = "UNICODE";
/// A custom emoji, one every keyboard has, a sticker, all those of a server.
pub const KINDS: [&str; 4] = ["EMOJI", UNICODE, "STICKER", "SOURCE_GUILD"];
/// The first one is kept for a sanction the bot doesn't know.
pub const SANCTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];
/// The sanctions that may end by themselves.
pub const LASTING: [&str; 3] = ["TIMEOUT", "BAN", "JAIL"];
/// A year.
pub const MOST_MINUTES: i32 = 365 * 24 * 60;
const LONGEST_KEY: usize = 64;
pub const LONGEST_NAME: usize = 100;
pub const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// What starts with an emoji: a pictogram, a flag, or a digit in its key.
static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Extended_Pictographic}|[\x{1F1E6}-\x{1F1FF}]{2}|[0-9#*]\x{FE0F}?\x{20E3})")
        .expect("the pattern is valid")
});

// The rest of the row comes from what is picked.
#[form(schema = emoji_ban_rule, fields = [action, duration_min, key])]
pub struct EmojiBan;

/// An emoji, a sticker or a server picked in the page, or refused already: what
/// `EmojiBan::PICKED` holds, as JSON.
#[derive(Deserialize, Serialize)]
pub struct Picked {
    pub kind: String,
    pub key: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
}

/// An emoji, a sticker or a server to refuse, already checked.
pub struct NewEmojiBan {
    pub kind: String,
    pub key: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub action: String,
    pub duration_min: Option<i32>,
}

impl EmojiBan {
    pub const NAME: &'static str = "emoji_ban";
    /// Sent instead of `key`, the emoji written by hand.
    pub const PICKED: &'static str = "picked";

    /// What was picked; without it, the emoji written.
    fn picked(&self) -> Picked {
        let sent = self.form.fields()[Self::PICKED].value();
        serde_json::from_str(sent).unwrap_or_else(|_| Picked {
            kind: UNICODE.to_string(),
            key: self.cleaned::<String>("key").unwrap_or_default(),
            name: None,
            icon_url: None,
        })
    }

    /// The rule sent, once valid.
    pub fn rule(&self) -> NewEmojiBan {
        let picked = self.picked();
        let action = self.cleaned::<String>("action").unwrap_or_default();
        let minutes = self
            .cleaned::<i32>("duration_min")
            .filter(|_| LASTING.contains(&action.as_str()))
            .map(|minutes| minutes.clamp(1, MOST_MINUTES));
        NewEmojiBan {
            key: key_in(&picked.kind, &picked.key).unwrap_or_default(),
            kind: picked.kind,
            name: picked
                .name
                .map(|name| cut_text(&name, LONGEST_NAME).to_string()),
            icon_url: picked
                .icon_url
                .filter(|icon| icon.starts_with(DISCORD_IMAGES)),
            action,
            duration_min: minutes,
        }
    }
}

/// What identifies the emoji, the sticker or the server; `None` when it can't be
/// one. An emoji is kept without its skin tone nor the mark asking for its
/// colours.
pub fn key_in(kind: &str, sent: &str) -> Option<String> {
    let key = sent.trim();
    let (key, is_right) = if kind == UNICODE {
        let key: String = key
            .chars()
            .filter(|letter| !matches!(letter, '\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}'))
            .collect();
        let is_emoji = EMOJI.is_match(&key);
        (key, is_emoji)
    } else {
        (key.to_string(), is_discord_id(key))
    };
    (is_right && length(&key) <= LONGEST_KEY).then_some(key)
}

#[async_trait]
impl RuniqueForm for EmojiBan {
    fn customize(form: &mut Forms) {
        form.field(&HiddenField::new(Self::PICKED));
        form.field(&NumericField::integer("duration_min").min_i64(1, ""));
        leave_labels_to_page(form);
        // Asked by the browser alone: nothing is written beside what is picked.
        form.field_required("key", false)
            .field_attr("key", "required", "")
            .field_attr("key", "maxlength", "32")
            .field_attr("key", "class", "eb-unicode")
            .field_placeholder("key", "🍆")
            .field_attr("key", "aria-label", &t("dashboard.eb_unicode_title"));
        form.field_required("action", false)
            .field_label("action", &t("dashboard.eb_sanction"))
            .field_label("duration_min", &t("dashboard.eb_duration_min"));
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "action" && !SANCTIONS.contains(&self.form.fields()[name].value()) {
            self.add_value(name, SANCTIONS[0]);
        }
        true
    }

    /// The key is judged by its kind.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let picked = self.picked();
        if !KINDS.contains(&picked.kind.as_str()) {
            let why = t("api.emoji_ban_kind_invalid").into_owned();
            return Err(StrMap::from([("key".to_string(), why)]));
        }
        if key_in(&picked.kind, &picked.key).is_none() {
            let why = t("api.emoji_ban_invalid").into_owned();
            return Err(StrMap::from([("key".to_string(), why)]));
        }
        Ok(())
    }
}
