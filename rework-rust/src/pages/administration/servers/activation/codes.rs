//! The codes, and what the page says of each.
use runique::prelude::*;

use super::{KINDS, MINUTES_PER_DAY, MINUTES_PER_HOUR, PERMANENT};
use crate::layout::figures::ZONE;
use pages_core::dashboard::shared::writing::{
    local_dates::{DatedText, LocalDate, Written},
    translated_texts::{text, text_with},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Code {
    id: String,
    code: String,
    is_active: bool,
    used_by_guild_id: Option<String>,
    guild_name: Option<String>,
    access_type: String,
    duration_minutes: Option<i64>,
    label: Option<String>,
    access_expires_at: Option<DateTime<Utc>>,
    access_expired_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum State {
    Free,
    Used,
    Off,
}

#[derive(Serialize)]
pub(super) struct Row {
    id: String,
    code: String,
    label: Option<String>,
    /// What it is searched by, and picked by.
    words: String,
    state: &'static str,
    access: String,
    is_permanent: bool,
    /// When the access of its server ended, or how long it has left.
    ended: Option<DatedText>,
    left: Option<DatedText>,
    /// The one that used it.
    server: Option<UsedBy>,
    is_active: bool,
    remove: String,
    question: String,
}

#[derive(Serialize)]
struct UsedBy {
    id: String,
    name: String,
}

impl State {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Used => "used",
            Self::Off => "off",
        }
    }
}

impl Code {
    pub(super) fn state(&self) -> State {
        let is_used = self.used_by_guild_id.is_some();
        if is_used && self.access_expired_at.is_none() {
            State::Used
        } else if !is_used && self.is_active {
            State::Free
        } else {
            State::Off
        }
    }

    /// `Permanent`, `Essai 15 jours`.
    fn access(&self) -> String {
        let kind = KINDS.iter().find(|(kind, _)| *kind == self.access_type);
        let kind = text(kind.unwrap_or(&KINDS[0]).1);
        match self.duration_minutes.filter(|_| !self.is_permanent()) {
            Some(minutes) if minutes > 0 => format!("{kind} {}", length(minutes)),
            _ => kind,
        }
    }

    fn is_permanent(&self) -> bool {
        self.access_type == PERMANENT
    }
}

impl Row {
    pub(super) fn of(code: Code) -> Self {
        let words = [
            Some(&code.code),
            code.label.as_ref(),
            code.guild_name.as_ref(),
            code.used_by_guild_id.as_ref(),
        ];
        let words: Vec<&str> = words.into_iter().flatten().map(String::as_str).collect();
        let words = words.join("\n");
        let at = |date: &DateTime<Utc>| LocalDate::of(date, Written::DayAndTime, &ZONE);
        let expires_at = code.access_expires_at.as_ref();
        let expires_at = expires_at.filter(|_| code.access_expired_at.is_none());
        let question = match code.guild_name.as_deref() {
            Some(name) => format!(
                "{}\n{}",
                text_with("cns_codes_remove_used", &[("name", name)]),
                text("cns_codes_remove_used_desc")
            ),
            None => text_with("cns_codes_remove_free", &[("code", &code.code)]),
        };
        Self {
            words,
            state: code.state().id(),
            access: code.access(),
            is_permanent: code.is_permanent(),
            ended: code
                .access_expired_at
                .as_ref()
                .map(|date| DatedText::of("cns_codes_ended", at(date))),
            left: expires_at.map(|date| {
                let time = length(minutes_to(date));
                // Its `{date}` stays, which the browser writes.
                let said = text_with("cns_codes_left", &[("time", &time)]);
                DatedText::said(&said, at(date))
            }),
            remove: text(if code.used_by_guild_id.is_some() {
                "cns_codes_revoke"
            } else {
                "cns_codes_remove"
            }),
            question,
            server: code.used_by_guild_id.map(|id| UsedBy {
                id,
                name: code
                    .guild_name
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| text("cns_server_unknown")),
            }),
            is_active: code.is_active,
            id: code.id,
            code: code.code,
            label: code.label.filter(|label| !label.is_empty()),
        }
    }
}

/// How many minutes are left before `date`, the one under way included.
fn minutes_to(date: &DateTime<Utc>) -> i64 {
    let seconds = (*date - Utc::now()).num_seconds().max(0);
    (seconds as f64 / 60.0).ceil() as i64
}

/// `15 jours`, `2 heures 30 minutes`: the two largest units.
fn length(minutes: i64) -> String {
    let unit = |count: i64, name: &str| {
        let form = if count > 1 { "many" } else { "one" };
        text_with(
            &format!("da_age_{name}_{form}"),
            &[("count", &count.to_string())],
        )
    };
    let (days, hours) = (
        minutes / MINUTES_PER_DAY,
        minutes % MINUTES_PER_DAY / MINUTES_PER_HOUR,
    );
    let rest = minutes % MINUTES_PER_HOUR;
    let (first, second) = if days > 0 {
        (unit(days, "day"), (hours, "hour"))
    } else if hours > 0 {
        (unit(hours, "hour"), (rest, "minute"))
    } else {
        return unit(minutes.max(1), "minute");
    };
    match second {
        (0, _) => first,
        (count, name) => format!("{first} {}", unit(count, name)),
    }
}
