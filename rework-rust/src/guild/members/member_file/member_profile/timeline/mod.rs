//! Everything that happened to a member on the server, in one dated list.
//!
//! Each source keeps its table and gives events of the same shape; they are
//! merged and cut here. A page ends at a date: each source gives its latest
//! events before it, the merge keeps the first ones, and the date of the last
//! one kept starts the next page.
mod changes;
mod community;
mod event;
mod membership;
mod moderation;
mod support;

use std::future::Future;

use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};

use super::{Servers, rounded};
use base_database::db::now;
use base_writing::format::IsoDate;
use event::{Actor, Event, shortened, shortened_to};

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

/// What a source reads: the member's events before a date, the latest first.
#[derive(Clone, Copy)]
struct Page<'a> {
    servers: Servers<'a>,
    user_id: &'a str,
    before: NaiveDateTime,
    size: u64,
}

/// A page of events.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    items: Vec<Event>,
    /// The date the next page starts at; none after the last one.
    next_before: Option<IsoDate>,
}

pub async fn timeline_of_member(
    db: &ADb,
    servers: Servers<'_>,
    user_id: &str,
    before: Option<NaiveDateTime>,
    asked: &Asked,
) -> Timeline {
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
    events.sort_by(|one, other| other.at.cmp(&one.at).then_with(|| other.id.cmp(&one.id)));
    events.truncate(size as usize);

    let next = events
        .last()
        .filter(|_| events.len() as u64 == size)
        .map(|last| last.at);
    Timeline {
        items: events,
        next_before: next,
    }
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
