//! What the bot answers about the past messages.
use chrono_tz::Tz;
use runique::prelude::*;

use super::samples::{ShownSample, passages, text_part};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text_with,
};

/// `POST /automod/simulate`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub(super) draft: Found,
    pub(super) baseline: Option<Baseline>,
    pub(super) diff: Option<Diff>,
    pub(super) window: Window,
    pub(super) timezone: String,
    pub(super) scanned: i64,
    pub(super) exempted: i64,
    pub(super) truncated: bool,
    pub(super) approximate: bool,
    pub(super) duration_ms: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Found {
    pub(super) matched: i64,
    pub(super) authors: i64,
    pub(super) share: f64,
    pub(super) false_positive_hints: i64,
    pub(super) by_day: Vec<Day>,
    pub(super) top_channels: Vec<TopChannel>,
    pub(super) top_authors: Vec<TopAuthor>,
    pub(super) samples: Vec<Sample>,
}

#[derive(Deserialize)]
pub(super) struct Baseline {
    pub(super) matched: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Diff {
    pub(super) added: i64,
    pub(super) removed: i64,
    pub(super) added_samples: Vec<Sample>,
    pub(super) removed_samples: Vec<Sample>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Window {
    pub(super) days: i64,
    pub(super) from: DateTime<Utc>,
    pub(super) first_message_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub(super) struct Day {
    pub(super) date: String,
    pub(super) count: i64,
}

#[derive(Deserialize)]
pub(super) struct TopChannel {
    pub(super) name: String,
    pub(super) count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TopAuthor {
    pub(super) name: String,
    pub(super) count: i64,
    pub(super) is_staff: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sample {
    message_id: String,
    channel_id: String,
    channel_name: String,
    author_name: String,
    author_avatar: Option<String>,
    content: String,
    created_at: DateTime<Utc>,
    deleted: bool,
    detail: String,
    /// `[start, end[`, counted as JavaScript does.
    highlights: Vec<(usize, usize)>,
    false_positive_hint: Option<String>,
}

impl Sample {
    pub(super) fn shown(self, guild_id: &str, zone: &Tz, may_be_allowed: bool) -> ShownSample {
        let letters: Vec<u16> = self.content.encode_utf16().collect();
        let allowed = self
            .highlights
            .first()
            .filter(|_| may_be_allowed)
            .map_or_else(String::new, |(start, end)| {
                text_part(&letters, *start, *end)
                    .to_lowercase()
                    .trim()
                    .to_string()
            });
        ShownSample {
            passages: passages(&letters, self.highlights),
            href: format!(
                "https://discord.com/channels/{guild_id}/{}/{}",
                self.channel_id, self.message_id
            ),
            author: self.author_name,
            avatar: self.author_avatar.unwrap_or_default(),
            channel: self.channel_name,
            date: LocalDate::of(&self.created_at, Written::Moment, zone),
            is_deleted: self.deleted,
            detail: self.detail,
            hint: self.false_positive_hint.unwrap_or_default(),
            allowed_said: text_with("sim_allowed", &[("word", &allowed)]),
            allowed,
        }
    }
}
