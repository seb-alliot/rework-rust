//! `POST /api/dashboard/guilds/{guild_id}/emoji-bans`: an emoji members may not
//! use, or another sanction for one already refused
//! (`guild::automod::emoji_bans::add`).
use runique::{prelude::*, translation::t};

use crate::{
    common::{
        format::is_discord_id,
        sent_values::{cut, length},
    },
    entities::emoji_ban_rule,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const UNICODE: &str = "UNICODE";
/// A custom emoji, one every keyboard has, a sticker, all those of a server.
const KINDS: [&str; 4] = ["EMOJI", UNICODE, "STICKER", "SOURCE_GUILD"];
/// The first one is kept for a sanction the bot doesn't know.
const SANCTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];
/// The sanctions that may end by themselves.
const LASTING: [&str; 3] = ["TIMEOUT", "BAN", "JAIL"];
/// A year.
const MOST_MINUTES: i32 = 365 * 24 * 60;
const LONGEST_KEY: usize = 64;
const LONGEST_NAME: usize = 100;
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// What starts with an emoji: a pictogram, a flag, or a digit in its key.
static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Extended_Pictographic}|[\x{1F1E6}-\x{1F1FF}]{2}|[0-9#*]\x{FE0F}?\x{20E3})")
        .expect("the pattern is valid")
});

#[form(schema = emoji_ban_rule, fields = [kind, key, name, icon_url, action, duration_min])]
pub struct EmojiBan;

impl EmojiBan {
    pub const NAME: &'static str = "emoji_ban";
}

/// What identifies the emoji, the sticker or the server; `None` when it can't be
/// one. An emoji is kept without its skin tone nor the mark asking for its
/// colours.
fn key_in(kind: &str, sent: &str) -> Option<String> {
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
        for (name, why) in [
            ("kind", "api.emoji_ban_kind_invalid"),
            ("key", "api.emoji_ban_invalid"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        form.field_required("action", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "kind" if !KINDS.contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.emoji_ban_kind_invalid");
            }
            "name" => cut(sent, LONGEST_NAME).to_string(),
            "icon_url" if !sent.starts_with(DISCORD_IMAGES) => String::new(),
            "action" if !SANCTIONS.contains(&sent) => SANCTIONS[0].to_string(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// The key is judged by its kind, and the length by the sanction.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let kind = self.cleaned::<String>("kind").unwrap_or_default();
        let key = self.cleaned::<String>("key").unwrap_or_default();
        let Some(key) = key_in(&kind, &key) else {
            let why = t("api.emoji_ban_invalid").into_owned();
            return Err(StrMap::from([("key".to_string(), why)]));
        };
        self.add_value("key", &key);

        let action = self.cleaned::<String>("action").unwrap_or_default();
        let minutes = self
            .cleaned::<i32>("duration_min")
            .filter(|_| LASTING.contains(&action.as_str()))
            .map(|minutes| minutes.clamp(1, MOST_MINUTES).to_string());
        self.add_value("duration_min", &minutes.unwrap_or_default());
        Ok(())
    }
}
