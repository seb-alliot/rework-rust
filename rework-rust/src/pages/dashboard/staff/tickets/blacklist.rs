//! Who may no longer open a ticket, until when and why.
use std::borrow::Cow;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Rights;
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_tickets::setup::blacklist;
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{date_and_time, day, number, text, text_with},
};

const HOUR_IN_SECONDS: i64 = 3600;
const DAY_IN_SECONDS: i64 = 24 * HOUR_IN_SECONDS;
/// A ban that ends sooner ends soon.
const SOON_IN_DAYS: i64 = 7;

/// `/tickets/blacklist`, without the bans that ended.
#[derive(Deserialize)]
pub struct Bans {
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    user_id: String,
    username: Option<String>,
    avatar_url: Option<String>,
    reason: Option<String>,
    added_by_user_id: Option<String>,
    added_by_tag: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    allow_reopen: bool,
    created_at: DateTime<Utc>,
}

/// As `components/tickets/blacklist.html` takes it.
#[derive(Serialize)]
pub struct Blacklist<'a> {
    count: String,
    permanent: String,
    soon: String,
    rows: Vec<Row<'a>>,
    /// Whether the member lifts a ban.
    lifts: bool,
    durations: Vec<Duration>,
    reasons: Vec<String>,
}

#[derive(Serialize)]
struct Row<'a> {
    member: ShownMember,
    /// Without a picture.
    initial: String,
    /// What the search looks in.
    words: String,
    /// What the filter picks it with: `permanent` or `temporary`, and `reopen`.
    kinds: String,
    reason: Cow<'a, str>,
    added_by: Option<ShownMember>,
    added_on: String,
    allows_reopen: bool,
    until: Option<Until>,
    confirm: String,
    remove_label: String,
}

#[derive(Serialize)]
struct Until {
    left: String,
    /// The share of the ban gone, out of 100.
    gone: f64,
    title: String,
}

/// As `components/actions/segmented.html` takes it.
#[derive(Serialize)]
struct Duration {
    value: &'static str,
    label: String,
}

/// `None` when it can't be read.
pub async fn read(visit: &Visit) -> Option<Bans> {
    read_answer(blacklist::read(visit.engine(), visit.member.clone())).await
}

impl Bans {
    pub fn shown(&self, rights: &Rights, files: &MemberFiles<'_>, zone: &Tz) -> Blacklist<'_> {
        let now = Utc::now();
        let entries = &self.entries;
        let permanent = entries.iter().filter(|entry| entry.expires_at.is_none());
        let soon = entries.iter().filter(|entry| {
            let left = entry.expires_at.map(|end| (end - now).num_seconds());
            left.is_some_and(|left| left > 0 && left <= SOON_IN_DAYS * DAY_IN_SECONDS)
        });
        let durations = [
            ("day", "tkb2_d_day"),
            ("week", "tkb2_d_week"),
            ("month", "tkb2_d_month"),
            ("forever", "tkb2_d_forever"),
            ("custom", "tkb2_d_custom"),
        ];
        let reasons = [
            "tkb2_r_spam",
            "tkb2_r_abuse",
            "tkb2_r_insults",
            "tkb2_r_ads",
        ];
        Blacklist {
            count: number(entries.len() as i64),
            permanent: number(permanent.count() as i64),
            soon: number(soon.count() as i64),
            lifts: rights.deletes,
            durations: durations
                .into_iter()
                .map(|(value, label)| Duration {
                    value,
                    label: text(label),
                })
                .collect(),
            reasons: reasons.into_iter().map(text).collect(),
            rows: entries
                .iter()
                .map(|entry| Row::of(entry, files, zone, now))
                .collect(),
        }
    }
}

impl<'a> Row<'a> {
    fn of(entry: &'a Entry, files: &MemberFiles, zone: &Tz, now: DateTime<Utc>) -> Self {
        let username = entry.username.as_deref().filter(|name| !name.is_empty());
        let name = username.unwrap_or(&entry.user_id);
        let mut member = files.show(&entry.user_id, None, entry.avatar_url.as_deref());
        member.name = format!("@{name}");
        let kinds = [
            if entry.expires_at.is_some() {
                "temporary"
            } else {
                "permanent"
            },
            if entry.allow_reopen { "reopen" } else { "" },
        ];
        Self {
            initial: username
                .and_then(|name| name.chars().next())
                .map_or_else(|| "?".to_string(), |first| first.to_uppercase().to_string()),
            words: [
                username,
                Some(&entry.user_id),
                entry.reason.as_deref(),
                entry.added_by_tag.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n")
            .to_lowercase(),
            kinds: kinds.join(" ").trim().to_string(),
            reason: entry
                .reason
                .as_deref()
                .filter(|reason| !reason.is_empty())
                .map_or_else(|| text("e1_tickets_bl_no_reason").into(), Cow::Borrowed),
            added_by: entry.added_by_tag.as_deref().map(|tag| {
                let id = entry.added_by_user_id.as_deref().unwrap_or_default();
                let mut author = files.show(id, Some(tag), None);
                if id.is_empty() {
                    author.file = None;
                }
                author.name = tag.to_string();
                author
            }),
            added_on: text_with("tkb2_added_on", &[("date", &day(&entry.created_at, zone))]),
            allows_reopen: entry.allow_reopen,
            until: entry
                .expires_at
                .map(|end| Until::of(end, entry.created_at, zone, now)),
            confirm: text_with("e1_tickets_bl_remove_desc", &[("name", name)]),
            remove_label: text_with("tkb2_remove_aria", &[("name", name)]),
            member,
        }
    }
}

impl Until {
    fn of(end: DateTime<Utc>, start: DateTime<Utc>, zone: &Tz, now: DateTime<Utc>) -> Self {
        let left = (end - now).num_seconds().max(0);
        let whole = (end - start).num_seconds().max(1);
        let days = (left as f64 / DAY_IN_SECONDS as f64).ceil() as i64;
        let hours = ((left as f64 / HOUR_IN_SECONDS as f64).ceil() as i64).max(1);
        Self {
            left: if days > 1 {
                text_with("tkb2_days_left", &[("n", &days.to_string())])
            } else {
                text_with("tkb2_hours_left", &[("n", &hours.to_string())])
            },
            gone: ((1.0 - left as f64 / whole as f64) * 100.0)
                .clamp(0.0, 100.0)
                .round(),
            title: text_with(
                "e1_tickets_bl_until",
                &[("date", &date_and_time(&end, zone))],
            ),
        }
    }
}
