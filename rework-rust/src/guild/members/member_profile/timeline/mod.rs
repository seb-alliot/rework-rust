//! Everything that happened to a member on the server, in one dated list.
//!
//! Each source keeps its table and gives events of the same shape; they are
//! merged and cut here. A page ends at a date: each source gives its latest
//! events before it, the merge keeps the first ones, and the date of the last
//! one kept starts the next page.
mod changes;
mod community;
mod membership;
mod moderation;
mod support;

use std::future::Future;

use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};

use super::{Servers, rounded};
use crate::common::{
    db::now,
    format::iso_date,
    sent_values::{cut, length},
};

const MEMBERSHIP: &str = "membership";
const MODERATION: &str = "moderation";
const SUPPORT: &str = "support";
const COMMUNITY: &str = "community";
const CHANGES: &str = "changes";

const CATEGORIES: [&str; 5] = [MEMBERSHIP, MODERATION, SUPPORT, COMMUNITY, CHANGES];

/// The events of a page: 40 unless asked otherwise.
const USUAL_PAGE: f64 = 40.0;
const SMALLEST_PAGE: f64 = 5.0;
const LARGEST_PAGE: f64 = 100.0;

/// The first page starts a little after now: an event of this very second
/// belongs to it.
const AHEAD: TimeDelta = TimeDelta::seconds(60);

/// The longest text shown under an event.
const LONGEST_TEXT: usize = 220;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub before: String,
    categories: String,
    limit: String,
}

impl Asked {
    /// The categories asked for, all of them when none is known.
    fn categories(&self) -> Vec<&str> {
        let asked: Vec<&str> = self
            .categories
            .split(',')
            .filter(|category| CATEGORIES.contains(category))
            .collect();
        if asked.is_empty() {
            CATEGORIES.to_vec()
        } else {
            asked
        }
    }

    fn page(&self) -> u64 {
        let asked = self.limit.trim().parse::<f64>().ok();
        let asked = asked.filter(|size| size.is_finite() && *size != 0.0);
        asked
            .unwrap_or(USUAL_PAGE)
            .clamp(SMALLEST_PAGE, LARGEST_PAGE) as u64
    }
}

#[derive(Serialize)]
pub struct Event {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    category: &'static str,
    at: String,
    #[serde(skip)]
    date: NaiveDateTime,
    title: String,
    description: Option<String>,
    actor: Option<Actor>,
    /// The page of the dashboard that tells more.
    link: Option<String>,
    tone: &'static str,
}

#[derive(Serialize)]
struct Actor {
    id: Option<String>,
    name: Option<String>,
}

impl Actor {
    fn known(id: String, name: Option<String>) -> Option<Self> {
        Some(Self { id: Some(id), name })
    }

    /// Nobody without an identifier.
    fn if_any(id: Option<String>, name: Option<String>) -> Option<Self> {
        id.and_then(|id| Self::known(id, name))
    }
}

impl Event {
    /// A neutral event with its title alone: the sources add the rest.
    fn new(
        category: &'static str,
        kind: &str,
        id: String,
        date: NaiveDateTime,
        title: String,
    ) -> Self {
        Self {
            id,
            kind: kind.to_string(),
            category,
            at: iso_date(&date),
            date,
            title,
            description: None,
            actor: None,
            link: None,
            tone: "neutral",
        }
    }

    fn described(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
    }

    fn by(mut self, actor: Option<Actor>) -> Self {
        self.actor = actor;
        self
    }

    fn linked(mut self, link: String) -> Self {
        self.link = Some(link);
        self
    }

    fn toned(mut self, tone: &'static str) -> Self {
        self.tone = tone;
        self
    }
}

/// What a source reads: the member's events before a date, the latest first.
#[derive(Clone, Copy)]
struct Page<'a> {
    servers: Servers<'a>,
    user_id: &'a str,
    before: NaiveDateTime,
    size: u64,
}

pub async fn of(
    db: &ADb,
    servers: Servers<'_>,
    user_id: &str,
    before: Option<NaiveDateTime>,
    asked: &Asked,
) -> Value {
    let size = asked.page();
    let page = Page {
        servers,
        user_id,
        before: before.unwrap_or_else(|| now() + AHEAD),
        size,
    };
    let wanted = asked.categories();
    let wants = |category: &str| wanted.contains(&category);

    let sources = tokio::join!(
        tolerated(
            wants(MEMBERSHIP),
            "arrivées",
            membership::arrivals(db, page)
        ),
        tolerated(wants(MEMBERSHIP), "invités", membership::invited(db, page)),
        tolerated(
            wants(MODERATION),
            "sanctions",
            moderation::sanctions(db, page)
        ),
        tolerated(
            wants(MODERATION),
            "signalements",
            moderation::reports(db, page)
        ),
        tolerated(
            wants(MODERATION),
            "contestations",
            moderation::appeals(db, page)
        ),
        tolerated(
            wants(MODERATION),
            "comptes liés",
            moderation::linked_accounts(db, page)
        ),
        tolerated(
            wants(MODERATION),
            "vérifications",
            moderation::verifications(db, page)
        ),
        tolerated(wants(SUPPORT), "tickets", support::tickets(db, page)),
        tolerated(wants(SUPPORT), "avis", support::ratings(db, page)),
        tolerated(
            wants(COMMUNITY),
            "suggestions",
            community::suggestions(db, page)
        ),
        tolerated(
            wants(COMMUNITY),
            "formulaires",
            community::form_answers(db, page)
        ),
        tolerated(
            wants(COMMUNITY),
            "giveaways",
            community::giveaway_wins(db, page)
        ),
        tolerated(
            wants(COMMUNITY),
            "réputation",
            community::reputation(db, page)
        ),
        tolerated(
            wants(CHANGES),
            "journal Discord",
            changes::discord_changes(db, page)
        ),
        tolerated(wants(CHANGES), "identité", changes::identity(db, page)),
    );
    let (a, b, c, d, e, f, g, h, i, j, k, l, m, n, o) = sources;
    let mut events: Vec<Event> = [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o]
        .into_iter()
        .flatten()
        .collect();
    events.sort_by(|one, other| {
        other
            .date
            .cmp(&one.date)
            .then_with(|| other.id.cmp(&one.id))
    });
    events.truncate(size as usize);

    let next = events
        .last()
        .filter(|_| events.len() as u64 == size)
        .map(|last| last.at.as_str());
    json!({ "items": events, "nextBefore": next })
}

/// The events of a source, none when the reader doesn't want its category. A
/// source that fails must not empty the whole timeline.
async fn tolerated(
    is_wanted: bool,
    name: &str,
    source: impl Future<Output = Result<Vec<Event>, DbErr>>,
) -> Vec<Event> {
    if !is_wanted {
        return Vec::new();
    }
    source.await.unwrap_or_else(|error| {
        tracing::warn!(%error, source = name, "source de la chronologie illisible");
        Vec::new()
    })
}

/// `text` for the line under an event, shortened; nothing for an empty one.
fn shortened(text: Option<&str>) -> Option<String> {
    shortened_to(text, LONGEST_TEXT)
}

fn shortened_to(text: Option<&str>, longest: usize) -> Option<String> {
    let text = text.filter(|text| !text.is_empty())?;
    Some(if length(text) > longest {
        format!("{}…", cut(text, longest - 1))
    } else {
        text.to_string()
    })
}

const HOUR: f64 = 3_600.0;
const DAY: f64 = 86_400.0;

/// `seconds` in the unit that fits; nothing for no time at all.
fn span(seconds: i64) -> Option<String> {
    if seconds == 0 {
        return None;
    }
    let seconds = seconds as f64;
    let (key, unit) = if seconds < HOUR {
        ("api.member_span_minutes", 60.0)
    } else if seconds < DAY {
        ("api.member_span_hours", HOUR)
    } else {
        ("api.member_span_days", DAY)
    };
    Some(tf(key, &[rounded(seconds / unit)]))
}
