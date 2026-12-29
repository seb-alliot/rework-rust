//! What each tab of the page shows.
use runique::{chrono_tz::Tz, prelude::*};

use super::bot_answers::{Confession, Reveal, Settings};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

/// The confessions, the latest first. The page never knows who wrote them.
#[derive(Serialize)]
pub(super) struct Messages {
    has_channel: bool,
    list: Vec<ShownConfession>,
}

#[derive(Serialize)]
struct ShownConfession {
    number: i64,
    content: String,
    date: LocalDate,
    /// Empty without any.
    replies: String,
    is_removed: bool,
    status: Option<Status>,
}

/// What a confession that isn't simply published says of itself.
#[derive(Serialize)]
struct Status {
    label: String,
    tone: &'static str,
}

/// An administrator who read the name of an author.
#[derive(Serialize)]
pub(super) struct ShownReveal {
    by: ShownMember,
    of: String,
    date: LocalDate,
    reason: String,
}

#[derive(Serialize)]
pub(super) struct SettingsTab {
    channels: Vec<Choice>,
    channel_id: String,
    log_id: String,
    cooldown: i64,
    reply_cooldown: i64,
    shows_author: bool,
    is_reviewed: bool,
}

impl Messages {
    pub(super) fn of(settings: &Settings, told: Vec<Confession>, zone: &Tz) -> Self {
        Self {
            has_channel: is_named(settings.channel_id.as_ref()),
            list: told
                .into_iter()
                .map(|confession| ShownConfession::of(confession, zone))
                .collect(),
        }
    }
}

impl ShownConfession {
    fn of(told: Confession, zone: &Tz) -> Self {
        let is_removed = told.deleted_at.is_some();
        let status = match told.status.as_str() {
            _ if is_removed => Some(("cfs_status_removed", "danger")),
            "PENDING" => Some(("cfs_status_pending", "warning")),
            "REJECTED" => Some(("cfs_status_refused", "danger")),
            _ => None,
        };
        Self {
            number: told.number,
            date: LocalDate::of(&told.created_at, Written::DayAndTime, zone),
            replies: if told.replies > 0 {
                text_with("cfs_replies", &[("count", &told.replies.to_string())])
            } else {
                String::new()
            },
            is_removed,
            status: status.map(|(label, tone)| Status {
                label: text(label),
                tone,
            }),
            content: told.content,
        }
    }
}

impl ShownReveal {
    pub(super) fn of(reveal: Reveal, files: &MemberFiles<'_>, zone: &Tz) -> Self {
        let of = if reveal.is_reply {
            "cfs_reveal_reply"
        } else {
            "cfs_reveal_confession"
        };
        Self {
            by: files.show(&reveal.revealed_by, Some(&reveal.revealed_by_name), None),
            of: text_with(of, &[("number", &reveal.number.to_string())]),
            date: LocalDate::of(&reveal.created_at, Written::DayAndTime, zone),
            reason: reveal
                .reason
                .unwrap_or_else(|| text("cfs_reveal_no_reason")),
        }
    }
}

impl SettingsTab {
    pub(super) fn of(saved: Settings, channels: Vec<Choice>) -> Self {
        let used = [&saved.channel_id, &saved.log_channel_id];
        Self {
            channels: with_missing_choices(channels, &used, &text("fun_channel_gone")),
            cooldown: saved.cooldown_seconds,
            reply_cooldown: saved.reply_cooldown_seconds,
            shows_author: saved.show_author,
            is_reviewed: saved.review_enabled,
            channel_id: saved.channel_id.unwrap_or_default(),
            log_id: saved.log_channel_id.unwrap_or_default(),
        }
    }
}

/// The bot takes an empty channel for none.
fn is_named(channel_id: Option<&String>) -> bool {
    channel_id.is_some_and(|id| !id.is_empty())
}
