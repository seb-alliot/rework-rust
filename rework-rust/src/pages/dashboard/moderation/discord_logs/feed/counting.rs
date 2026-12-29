//! How much a view holds, by part of its period, and since it was shown.
use std::collections::HashSet;

use runique::chrono::{TimeDelta, Timelike};
use runique::prelude::*;

use super::{
    entries::LogEntry,
    reading::{MOST_READ, Reader},
};
use guild_discord_logs::journal::{
    Instant, Reading,
    activity::{self, Activity, Bucket, busiest},
    entries,
    periods::Span,
};

impl Reader<'_> {
    /// How many entries the view has, in the part of the period picked.
    pub async fn count(&self) -> Result<u64, DbErr> {
        let before = self.window().from - TimeDelta::milliseconds(1);
        self.count_since(before).await
    }

    /// How much happened. `whole`: every entry of the period, when they were read.
    pub async fn activity(&self, whole: Option<&[LogEntry]>) -> Result<Activity, DbErr> {
        if let Some(entries) = whole.filter(|_| self.is_read_whole()) {
            // What a shortcut keeps isn't compared: the period before isn't read.
            let previous = if self.view.source.journal().is_none() {
                let before = Span {
                    from: self.span.previous_from(),
                    to: self.span.from,
                    ..self.span
                };
                self.whole(before, MOST_READ).await?.len()
            } else {
                0
            };
            return Ok(self.counted(entries, previous));
        }
        let Some(source) = self.view.source.journal() else {
            return Ok(self.counted(&[], 0));
        };
        let filters = self.filters();
        let reading = Reading {
            guild_id: self.guild_id,
            source,
            filters: &filters,
            span: self.span,
        };
        activity::count(self.db, &reading, &self.clock.zone).await
    }

    /// The same as `journal::activity::count`, for entries already read.
    pub fn counted(&self, entries: &[LogEntry], previous: usize) -> Activity {
        let parts = self.span.parts(&self.clock.zone).into_iter();
        let buckets: Vec<Bucket> = parts
            .map(|part| {
                let within: Vec<&LogEntry> = entries
                    .iter()
                    .filter(|entry| entry.at >= part.from && entry.at < part.to)
                    .collect();
                let modules = by_count(within.iter().map(|entry| entry.module.as_str()));
                let top = modules.into_iter().next().map(|(module, _)| module);
                Bucket::of(part, within.len() as i64, top)
            })
            .collect();
        let mut hours = [0_i64; 24];
        for entry in entries {
            hours[entry.at.with_timezone(&self.clock.zone).hour() as usize] += 1;
        }
        let most = hours.iter().copied().max().filter(|most| *most > 0);
        let peak_hour = most.and_then(|most| hours.iter().position(|count| *count == most));
        let people: HashSet<&str> = entries.iter().map(LogEntry::person).collect();
        Activity {
            granularity: self.span.unit,
            total: entries.len() as i64,
            previous_total: previous as i64,
            people: people.len() as i64,
            peak_bucket_key: busiest(&buckets).map(|bucket| bucket.key.clone()),
            peak_hour: peak_hour.map(|hour| hour as i64),
            average_per_day: 0.0,
            buckets,
        }
    }

    /// How many entries of the view came after `since`.
    pub async fn count_since(&self, since: Instant) -> Result<u64, DbErr> {
        let span = Span {
            from: since + TimeDelta::milliseconds(1),
            ..self.window()
        };
        if span.from >= span.to {
            return Ok(0);
        }
        if self.is_read_whole() {
            return Ok(self.whole(span, MOST_READ).await?.len() as u64);
        }
        let Some(source) = self.view.source.journal() else {
            return Ok(0);
        };
        let filters = self.filters();
        let reading = Reading {
            guild_id: self.guild_id,
            source,
            filters: &filters,
            span,
        };
        entries::count_since(self.db, &reading, since).await
    }
}

/// Each value with how many times it comes, the most frequent first.
pub fn by_count<'a>(values: impl Iterator<Item = &'a str>) -> Vec<(String, i64)> {
    let mut counts: HashMap<&str, i64> = HashMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    let mut counts: Vec<_> = counts
        .into_iter()
        .map(|(value, count)| (value.to_string(), count))
        .collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
}
