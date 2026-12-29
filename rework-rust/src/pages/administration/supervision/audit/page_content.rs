//! What the page shows of what is asked.
use std::collections::{BTreeMap, HashSet};

use runique::chrono::{Datelike, NaiveDate, SecondsFormat};
use runique::prelude::{serde_json::to_string_pretty, *};

use super::{
    bot_answers::{Counted, Entry},
    wording,
};
use administration_frame::figures::{Fact, ZONE};
use tools::writing::clock::long_day;
use tools::{
    figures::measures::PageTab,
    forms::form_choices::SelectOption,
    writing::{
        local_dates::LocalDate,
        translated_texts::{Texts, number, text},
    },
};

/// What `pages/administration/audit.html` shows.
#[derive(Serialize)]
pub(super) struct AuditPage {
    /// Why there is no journal.
    pub(super) failure: Option<String>,
    pub(super) search: String,
    pub(super) figures: Vec<Figure>,
    pub(super) windows: Vec<PageTab>,
    pub(super) outcomes: Vec<PageTab>,
    /// Empty when the journal holds none.
    pub(super) groups: Vec<Group>,
    pub(super) days: Vec<Day>,
    /// The next lines, if any.
    pub(super) more: Option<String>,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Figure {
    /// How the script finds it.
    name: &'static str,
    label: String,
    value: String,
}

/// The actions of a domain, in the filter.
#[derive(Serialize)]
pub(super) struct Group {
    label: String,
    options: Vec<SelectOption>,
}

#[derive(Serialize)]
pub(super) struct Day {
    /// `2026-12-21`: what joins the lines added to those of the same day.
    key: String,
    label: String,
    count: String,
    lines: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    title: String,
    domain: String,
    summary: String,
    icon: &'static str,
    tone: &'static str,
    actor: String,
    actor_id: String,
    target: Option<Target>,
    time: LocalDate,
    has_failed: bool,
    facts: Vec<Fact>,
    metadata: Option<String>,
    /// Its cells in the export.
    cells: [String; 7],
}

#[derive(Serialize)]
struct Target {
    kind: String,
    id: String,
}

pub(super) fn figures(entries: &[Entry], types: usize) -> Vec<Figure> {
    let failed = entries.iter().filter(|entry| entry.has_failed()).count();
    let actors: HashSet<&str> = entries
        .iter()
        .map(|entry| entry.actor_id.as_str())
        .collect();
    [
        ("entries", "cns_aud_entries", entries.len()),
        ("failures", "cns_aud_failures", failed),
        ("actors", "cns_aud_actors", actors.len()),
        ("types", "cns_aud_types", types),
    ]
    .into_iter()
    .map(|(name, label, count)| Figure {
        name,
        label: text(label),
        value: number(count as i64),
    })
    .collect()
}

pub(super) fn groups(actions: Vec<Counted>, picked: &str) -> Vec<Group> {
    let mut groups: BTreeMap<String, Vec<SelectOption>> = BTreeMap::new();
    for Counted { action, count } in actions {
        let options = groups.entry(wording::domain(&action)).or_default();
        options.push(SelectOption {
            label: format!("{} ({count})", wording::action(&action)),
            picked: action == picked,
            value: action,
        });
    }
    groups
        .into_iter()
        .map(|(label, options)| Group { label, options })
        .collect()
}

/// The lines under their day: a journal reads badly without any mark.
pub(super) fn days(entries: Vec<Entry>) -> Vec<Day> {
    let today = Utc::now().with_timezone(&ZONE).date_naive();
    let mut days: Vec<(NaiveDate, Vec<Line>)> = Vec::new();
    for entry in entries {
        let date = entry.created_at.with_timezone(&ZONE).date_naive();
        let line = Line::of(entry);
        match days.last_mut() {
            Some((day, lines)) if *day == date => lines.push(line),
            _ => days.push((date, vec![line])),
        }
    }
    days.into_iter()
        .map(|(date, lines)| Day {
            key: date.to_string(),
            label: day_name(date, today),
            count: number(lines.len() as i64),
            lines,
        })
        .collect()
}

fn day_name(date: NaiveDate, today: NaiveDate) -> String {
    match (today - date).num_days() {
        0 => text("cns_aud_today"),
        1 => text("cns_aud_yesterday"),
        _ => format!("{} {}", long_day(date), date.year()),
    }
}

/// The icon and the tone of what an action is about.
fn action_look(action: &str) -> (&'static str, &'static str) {
    match wording::domain_of(action) {
        "broadcast" => ("megaphone", "warning"),
        "guild" => ("server", "primary"),
        "shard" => ("zap", "info"),
        "admin" => ("shield-check", "danger"),
        "blacklist" => ("ban", "danger"),
        "whitelabel" => ("layers", "info"),
        "gdpr" => ("shield-check", "neutral"),
        "site" => ("layers", "primary"),
        "banned_word" => ("ban", "warning"),
        _ => ("clipboard-list", "neutral"),
    }
}

impl Line {
    pub(super) fn of(entry: Entry) -> Self {
        let (icon, tone) = action_look(&entry.action);
        let time = entry.created_at.with_timezone(&ZONE).format("%H:%M:%S");
        let kind = entry.target_type.as_deref().filter(|kind| !kind.is_empty());
        let target = entry.target_id.as_deref().filter(|id| !id.is_empty());
        let actor = entry.actor_name.as_ref().unwrap_or(&entry.actor_id);
        Self {
            title: wording::action(&entry.action),
            domain: wording::domain(&entry.action),
            icon,
            tone,
            target: target.map(|id| Target {
                kind: kind.map_or_else(|| text("cns_aud_target"), wording::target),
                id: id.to_string(),
            }),
            time: LocalDate::exact_time(&entry.created_at, time.to_string()),
            has_failed: entry.has_failed(),
            facts: entry.facts(),
            metadata: entry
                .metadata
                .as_ref()
                .and_then(|metadata| to_string_pretty(metadata).ok()),
            cells: [
                entry
                    .created_at
                    .to_rfc3339_opts(SecondsFormat::Millis, true),
                entry.action.clone(),
                actor.clone(),
                entry.target_id.clone().unwrap_or_default(),
                entry.outcome.clone(),
                entry.summary.clone(),
                entry.ip.clone().unwrap_or_default(),
            ],
            actor: actor.clone(),
            actor_id: entry.actor_id.clone(),
            summary: entry.summary,
        }
    }
}
