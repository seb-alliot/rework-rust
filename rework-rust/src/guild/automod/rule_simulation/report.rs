//! What the rule tried would have done, told to who set it.
// Bot: ruleSimulationService.ts, `simulateRule`, `summarize`.
use runique::chrono::TimeDelta;
use runique::chrono_tz::Tz;
use runique::{prelude::*, translation::Lang};

use super::{
    history::Past,
    matching::{Found, Match, hint},
};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};

const MOST_SAMPLES: usize = 50;
/// The samples of what a change adds or takes away.
const MOST_CHANGED: usize = 20;
const MOST_TOPS: usize = 8;
/// In UTF-16 units, as a browser counts them.
const LONGEST_SAMPLE: usize = 1000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    matched: usize,
    authors: usize,
    /// Among the messages read, in percent.
    share: f64,
    by_day: Vec<Day>,
    top_channels: Vec<TopChannel>,
    top_authors: Vec<TopAuthor>,
    /// The newest first.
    samples: Vec<Sample>,
    /// How many of all those found may be mistakes.
    false_positive_hints: usize,
}

#[derive(Serialize)]
struct Day {
    date: String,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TopChannel {
    channel_id: String,
    name: String,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TopAuthor {
    user_id: String,
    name: String,
    avatar: Option<String>,
    count: usize,
    is_staff: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    message_id: String,
    channel_id: String,
    channel_name: String,
    author_id: String,
    author_name: String,
    author_avatar: Option<String>,
    content: String,
    created_at: String,
    deleted: bool,
    detail: String,
    highlights: Vec<(usize, usize)>,
    false_positive_hint: Option<String>,
}

/// What the rule tried changes to the one in service.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    added: usize,
    removed: usize,
    added_samples: Vec<Sample>,
    removed_samples: Vec<Sample>,
}

/// The messages read, and what is needed to tell about them.
pub struct Scene<'a> {
    pub messages: &'a [Past],
    pub staff: &'a HashSet<String>,
    pub zone: Tz,
    pub days: Vec<String>,
    pub lang: Lang,
}

/// The days a window of `days` until `now` touches, from the oldest: the first one, already
/// started, is kept for no message to be left out.
pub fn days_until(now: NaiveDateTime, days: i64, zone: Tz) -> Vec<String> {
    let past = (0..=days).rev().map(|ago| now - TimeDelta::days(ago));
    let mut keys: Vec<String> = past.map(|at| day_of(at, zone)).collect();
    keys.dedup();
    keys
}

fn day_of(at: NaiveDateTime, zone: Tz) -> String {
    let local = at.and_utc().with_timezone(&zone);
    local.format("%Y-%m-%d").to_string()
}

/// Counts what has the same key, in the order it was first met.
struct Tally<'a, T> {
    places: HashMap<&'a str, usize>,
    rows: Vec<(T, usize)>,
}

impl<'a, T> Tally<'a, T> {
    fn new() -> Self {
        Self {
            places: HashMap::new(),
            rows: Vec::new(),
        }
    }

    fn count(&mut self, key: &'a str, row: impl FnOnce() -> T) {
        let next = self.rows.len();
        let place = *self.places.entry(key).or_insert(next);
        if place == next {
            self.rows.push((row(), 0));
        }
        self.rows[place].1 += 1;
    }

    /// The most met first.
    fn tops(mut self) -> impl Iterator<Item = (T, usize)> {
        self.rows
            .sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        self.rows.into_iter().take(MOST_TOPS)
    }
}

impl Scene<'_> {
    pub fn summary(&self, found: &Found) -> Summary {
        let mut by_day: HashMap<String, usize> = HashMap::new();
        let (mut channels, mut authors) = (Tally::new(), Tally::new());
        let mut hints = 0;
        for (message, matched) in self.newest_first(found) {
            *by_day
                .entry(day_of(message.created_at, self.zone))
                .or_default() += 1;
            channels.count(&message.channel_id, || message);
            authors.count(&message.author_id, || message);
            hints += usize::from(self.hint(message, matched).is_some());
        }
        let share = if self.messages.is_empty() {
            0.0
        } else {
            found.len() as f64 / self.messages.len() as f64 * 100.0
        };
        Summary {
            matched: found.len(),
            authors: authors.rows.len(),
            share: (share * 100.0).round() / 100.0,
            by_day: self
                .days
                .iter()
                .map(|date| Day {
                    count: by_day.get(date).copied().unwrap_or(0),
                    date: date.clone(),
                })
                .collect(),
            top_channels: channels
                .tops()
                .map(|(message, count)| TopChannel {
                    channel_id: message.channel_id.clone(),
                    name: message.channel_name.clone(),
                    count,
                })
                .collect(),
            top_authors: authors
                .tops()
                .map(|(message, count)| TopAuthor {
                    user_id: message.author_id.clone(),
                    name: message.author_name.clone(),
                    avatar: message.author_avatar.clone(),
                    count,
                    is_staff: self.staff.contains(&message.author_id),
                })
                .collect(),
            samples: self
                .newest_first(found)
                .take(MOST_SAMPLES)
                .map(|(message, matched)| self.sample(message, matched))
                .collect(),
            false_positive_hints: hints,
        }
    }

    pub fn diff(&self, tried: &Found, in_service: &Found) -> Diff {
        let (added, added_samples) = self.only_in(tried, in_service);
        let (removed, removed_samples) = self.only_in(in_service, tried);
        Diff {
            added,
            removed,
            added_samples,
            removed_samples,
        }
    }

    /// What `found` has and `other` hasn't: how many, and the newest.
    fn only_in(&self, found: &Found, other: &Found) -> (usize, Vec<Sample>) {
        let alone = || found.iter().rev().filter(|(at, _)| !other.contains_key(at));
        let samples = alone().take(MOST_CHANGED);
        let samples = samples.map(|(at, matched)| self.sample(&self.messages[*at], matched));
        (alone().count(), samples.collect())
    }

    fn newest_first<'f>(&'f self, found: &'f Found) -> impl Iterator<Item = (&'f Past, &'f Match)> {
        let found = found.iter().rev();
        found.map(move |(at, matched)| (&self.messages[*at], matched))
    }

    fn hint(&self, message: &Past, matched: &Match) -> Option<String> {
        let is_by_staff = self.staff.contains(&message.author_id);
        hint(message, matched, is_by_staff, self.lang)
    }

    fn sample(&self, message: &Past, matched: &Match) -> Sample {
        let content = message.content.as_str();
        let in_units = |at: usize| length(&content[..at]);
        let highlights = matched.marked.iter();
        let highlights = highlights.map(|(start, end)| (in_units(*start), in_units(*end)));
        Sample {
            message_id: message.message_id.clone(),
            channel_id: message.channel_id.clone(),
            channel_name: message.channel_name.clone(),
            author_id: message.author_id.clone(),
            author_name: message.author_name.clone(),
            author_avatar: message.author_avatar.clone(),
            content: cut_text(content, LONGEST_SAMPLE).to_string(),
            created_at: iso_date(&message.created_at),
            deleted: message.is_deleted,
            detail: matched.said(self.lang),
            highlights: highlights
                .filter(|(_, end)| *end <= LONGEST_SAMPLE)
                .collect(),
            false_positive_hint: self.hint(message, matched),
        }
    }
}
