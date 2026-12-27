//! Reads the entries of a view. The journals are read a page at a time, and counted by
//! the database; the changes, the AutoMod and what a shortcut keeps are read whole, and
//! counted here.
use std::collections::HashSet;

use runique::{prelude::*, utils::aliases::ADb};

use super::{
    address::{Source, View},
    entries::LogEntry,
    presets,
};
use base_discord_people::identities;
use base_web::{page_cursor, response::Failure};
use dashboard_frame::visit::member_visit::Visit;
use guild_automod::discord_triggers;
use guild_discord_logs::{
    journal::{self, Filters, Reading, Source as Journal, entries, periods::Span},
    structural_changes,
};
use tools::writing::clock::Clock;

/// The most entries read to be counted here.
pub const MOST_READ: u64 = 3000;
/// The same for the changes and the AutoMod.
const MOST_RECORDS: u64 = 2000;
const FIRST_PAGE: u64 = 80;
const NEXT_PAGE: u64 = 200;
const MOST_PAGES: usize = 3;
const AVATAR_SIZE: u16 = 64;

pub struct Reader<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    pub view: &'a View,
    /// Of the whole period.
    pub span: Span,
    pub clock: Clock,
}

/// Some entries, the latest first, and where to go on from.
#[derive(Default)]
pub struct Listing {
    pub entries: Vec<LogEntry>,
    pub next: Option<String>,
}

/// Whether the member may read `source`: the page says nothing of a closed one.
pub async fn may_read(visit: &Visit, db: &ADb, source: Source) -> Result<bool, Failure> {
    let read = match source {
        Source::Staff => journal::check_read(db, &visit.member, Journal::Staff).await,
        Source::Discord => journal::check_read(db, &visit.member, Journal::Discord).await,
        Source::Changes => structural_changes::check_read(db, &visit.member).await,
        Source::Automod => discord_triggers::check_read(db, &visit.member).await,
    };
    match read {
        Ok(()) => Ok(true),
        Err(Failure::Refused(..)) => Ok(false),
        Err(failure) => Err(failure),
    }
}

/// The entry `id`, and the source it is of: the two journals share a table.
pub async fn find(
    db: &ADb,
    guild_id: &str,
    source: Source,
    id: &str,
) -> Result<Option<(LogEntry, Source)>, DbErr> {
    match source {
        Source::Staff | Source::Discord => {
            let found = entries::find(db, guild_id, id).await?;
            Ok(found.map(|entry| {
                let source = if entry.source == "discord" {
                    Source::Discord
                } else {
                    Source::Staff
                };
                (LogEntry::of_journal(entry, source), source)
            }))
        }
        Source::Changes => {
            let found = structural_changes::find(db, guild_id, id).await?;
            Ok(found.map(|change| (LogEntry::of_change(change), source)))
        }
        Source::Automod => {
            let found = discord_triggers::find(db, guild_id, id).await?;
            let found = named_triggers(db, guild_id, found.into_iter().collect()).await?;
            Ok(found.into_iter().next().map(|entry| (entry, source)))
        }
    }
}

async fn named_triggers(
    db: &ADb,
    guild_id: &str,
    rows: Vec<entities_protection::discord_auto_mod_event::Model>,
) -> Result<Vec<LogEntry>, DbErr> {
    let mut ids: Vec<&str> = rows.iter().map(|row| row.user_id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    let known = identities::of_members(db, guild_id, &ids, AVATAR_SIZE).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let name = known.get(&row.user_id).map(|member| member.name.clone());
            LogEntry::of_automod(row, name.as_deref())
        })
        .collect())
}

impl Reader<'_> {
    /// Whether the database can't filter and count what the view shows.
    pub fn is_read_whole(&self) -> bool {
        self.view.source.journal().is_none() || self.view.preset != presets::ALL
    }

    pub(super) fn filters(&self) -> Filters {
        Filters {
            who: self.view.who.clone(),
            modules: self.view.modules.clone(),
            channels: self.view.channels.clone(),
            search: self.view.search.clone(),
        }
    }

    /// The span of the part of the period picked, else the whole period.
    pub fn window(&self) -> Span {
        let day = self.view.day.as_deref();
        let parts = self.span.parts(&self.clock.zone);
        let picked = parts
            .into_iter()
            .find(|part| Some(part.key.as_str()) == day);
        picked.map_or(self.span, |part| Span {
            from: part.from,
            to: part.to,
            ..self.span
        })
    }

    /// Every entry of the view within `span`, `most` at the most.
    pub async fn whole(&self, span: Span, most: u64) -> Result<Vec<LogEntry>, DbErr> {
        let view = self.view;
        let instants = (span.from, span.to);
        let mut found = match view.source.journal() {
            Some(_) => self.page(span, None, most).await?.entries,
            None if view.source == Source::Changes => {
                let most = most.min(MOST_RECORDS);
                structural_changes::between(self.db, self.guild_id, instants, most)
                    .await?
                    .into_iter()
                    .map(LogEntry::of_change)
                    .collect()
            }
            None => {
                let most = most.min(MOST_RECORDS);
                let rows = discord_triggers::between(self.db, self.guild_id, instants, most);
                named_triggers(self.db, self.guild_id, rows.await?).await?
            }
        };
        // The journals were filtered by the database.
        let is_record = view.source.journal().is_none();
        found.retain(|entry| {
            presets::keeps(
                view.source,
                view.preset,
                &entry.module,
                &entry.event_type,
                entry.is_sensitive,
            ) && (!is_record || is_kept(view, entry))
        });
        Ok(found)
    }

    /// A page of a journal, after `cursor`.
    async fn page(&self, span: Span, cursor: Option<&str>, limit: u64) -> Result<Listing, DbErr> {
        let source = self.view.source;
        let Some(journal) = source.journal() else {
            return Ok(Listing::default());
        };
        let filters = self.filters();
        let reading = Reading {
            guild_id: self.guild_id,
            source: journal,
            filters: &filters,
            span,
        };
        let page = entries::page(self.db, &reading, cursor, limit).await?;
        Ok(Listing {
            entries: page
                .entries
                .into_iter()
                .map(|entry| LogEntry::of_journal(entry, source))
                .collect(),
            next: page.next_cursor,
        })
    }

    /// The entries of at least `days` whole days after `cursor`, unless they are too many.
    pub async fn days(&self, cursor: Option<&str>, days: usize) -> Result<Listing, DbErr> {
        let window = self.window();
        if self.is_read_whole() {
            let mut entries = self.whole(window, MOST_READ).await?;
            if let Some(cursor) = cursor {
                keep_after(&mut entries, cursor);
            }
            return Ok(Listing {
                entries,
                next: None,
            });
        }
        let mut read = self.page(window, cursor, FIRST_PAGE).await?;
        for _ in 1..MOST_PAGES {
            let seen: HashSet<_> = read
                .entries
                .iter()
                .map(|entry| self.clock.date(&entry.at))
                .collect();
            let Some(next) = read.next.as_deref().filter(|_| seen.len() <= days) else {
                break;
            };
            let page = self.page(window, Some(next), NEXT_PAGE).await?;
            read.entries.extend(page.entries);
            read.next = page.next;
        }
        Ok(read)
    }
}

/// The filters of the view on what isn't a journal.
fn is_kept(view: &View, entry: &LogEntry) -> bool {
    let is_in = |picked: &[String], value: &str| {
        picked.is_empty() || picked.iter().any(|picked| picked == value)
    };
    is_in(&view.who, &entry.actor.name)
        && is_in(&view.modules, &entry.module)
        && is_in(
            &view.channels,
            entry.channel_id.as_deref().unwrap_or_default(),
        )
        && (view.search.is_empty() || entry.says(&view.search))
}

/// Those under the line `cursor` names; none when it can't be read.
fn keep_after(entries: &mut Vec<LogEntry>, cursor: &str) {
    let Some(page_cursor::After(date, id)) = page_cursor::after_date(cursor) else {
        entries.clear();
        return;
    };
    let last = date.and_utc().timestamp_millis();
    entries.retain(|entry| {
        let at = entry.at.timestamp_millis();
        at < last || (at == last && entry.id < id)
    });
}
