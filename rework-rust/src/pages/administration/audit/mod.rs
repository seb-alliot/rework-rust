//! `/admin/audit`: who did what from the console, when and to what, as
//! `admin/Audit.svelte`. The journal is searched and filtered by the server;
//! `audit.js` opens a line, joins the lines added and writes the export.
mod wording;

use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, NaiveDate, SecondsFormat};
use runique::prelude::{
    serde_json::{Value, to_string_pretty},
    *,
};

use super::{
    console::Console,
    figures::{Fact, ZONE},
    visit::Visit,
};
use crate::{
    administration::audit_log,
    pages::dashboard::{
        shared::{
            local_dates::{LocalDate, Written},
            measures::PageTab,
            page_links::query_of,
            route_answers::{query_in, read_long_answer, read_long_answer_or_say},
            translated_texts::{Texts, number, text, texts},
        },
        staff::planning::clock::long_day,
    },
};

const TEMPLATE: &str = "pages/administration/audit.html";
const PATH: &str = "/admin/audit";
const PAGE: &str = "60";
const FAILED: &str = "FAILED";
const NOTHING: &str = "-";
/// How far back the journal is read, in hours; `0` for all of it.
const WINDOWS: [(&str, &str); 4] = [
    ("24", "cns_aud_window_day"),
    ("168", "cns_aud_window_week"),
    ("720", "cns_aud_window_month"),
    ("0", "cns_aud_window_all"),
];
const USUAL_WINDOW: &str = "168";
const OUTCOMES: [(&str, &str); 3] = [
    ("", "cns_filter_all"),
    ("OK", "cns_aud_ok"),
    (FAILED, "cns_aud_failures"),
];

const TEXTS: &[&str] = &[
    "aaud_exported",
    "cns_aud_all_actions",
    "cns_aud_by",
    "cns_aud_csv",
    "cns_aud_export",
    "cns_aud_failed",
    "cns_aud_figures",
    "cns_aud_metadata",
    "cns_aud_more",
    "cns_aud_none",
    "cns_aud_none_about",
    "cns_aud_outcome",
    "cns_aud_search",
    "cns_aud_type",
    "cns_aud_window",
    "cns_refresh",
    "cns_search_clear",
    "common_close",
    "common_reason_select_one",
    "d7_loading_error",
];

#[derive(Deserialize)]
pub struct Asked {
    search: Option<String>,
    action: Option<String>,
    outcome: Option<String>,
    hours: Option<String>,
    /// The last line of the page before.
    cursor: Option<String>,
}

/// The same once checked.
#[derive(Clone, Copy)]
struct Picked<'a> {
    search: &'a str,
    action: &'a str,
    outcome: &'static str,
    hours: &'static str,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Journal {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    actor_id: String,
    actor_name: Option<String>,
    target_type: Option<String>,
    target_id: Option<String>,
    summary: String,
    outcome: String,
    metadata: Option<Value>,
    ip: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Default, Deserialize)]
struct Actions {
    actions: Vec<Counted>,
}

#[derive(Deserialize)]
struct Counted {
    action: String,
    count: i64,
}

/// What `pages/administration/audit.html` shows.
#[derive(Serialize)]
struct AuditPage {
    /// Why there is no journal.
    failure: Option<String>,
    search: String,
    figures: Vec<Figure>,
    windows: Vec<PageTab>,
    outcomes: Vec<PageTab>,
    /// Empty when the journal holds none.
    groups: Vec<Group>,
    days: Vec<Day>,
    /// The next lines, if any.
    more: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Figure {
    /// How the script finds it.
    name: &'static str,
    label: String,
    value: String,
}

/// The actions of a domain, in the filter.
#[derive(Serialize)]
struct Group {
    label: String,
    options: Vec<ActionPick>,
}

#[derive(Serialize)]
struct ActionPick {
    value: String,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct Day {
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

pub async fn audit(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let cursor = asked.cursor.as_deref().unwrap_or_default();
    let journal = async {
        let query = query_in(&picked.journal(cursor))?;
        audit_log::read(visit.engine(), visit.admin(), query).await
    };
    // Without them, the filter isn't shown.
    let actions = audit_log::read_actions(visit.engine(), visit.admin());
    let (journal, actions) = tokio::join!(
        read_long_answer_or_say::<Journal>(journal),
        read_long_answer::<Actions>(actions),
    );
    let (journal, failure) = match journal {
        Ok(journal) => (journal, None),
        Err(why) => (Journal::default(), Some(why)),
    };
    let actions = actions.unwrap_or_default().actions;
    let console = Console::of(&visit.session, PATH).described(text("cns_aud_desc"));
    let page = AuditPage {
        failure,
        search: picked.search.to_string(),
        figures: figures(&journal.entries, actions.len()),
        windows: WINDOWS
            .into_iter()
            .map(|(hours, name)| pick(name, Picked { hours, ..picked }, hours == picked.hours))
            .collect(),
        outcomes: OUTCOMES
            .into_iter()
            .map(|(outcome, name)| {
                let is_picked = outcome == picked.outcome;
                pick(name, Picked { outcome, ..picked }, is_picked)
            })
            .collect(),
        groups: groups(actions, picked.action),
        more: journal.next_cursor.map(|cursor| picked.address(&cursor)),
        days: days(journal.entries),
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "audit", &page).await
}

impl<'a> Picked<'a> {
    fn of(asked: &'a Asked) -> Self {
        let among = |values: &[(&'static str, &str)], wanted: &Option<String>| {
            values
                .iter()
                .map(|(value, _)| *value)
                .find(|value| Some(*value) == wanted.as_deref())
        };
        Self {
            search: asked.search.as_deref().unwrap_or_default().trim(),
            action: asked.action.as_deref().unwrap_or_default(),
            outcome: among(&OUTCOMES, &asked.outcome).unwrap_or_default(),
            hours: among(&WINDOWS, &asked.hours).unwrap_or(USUAL_WINDOW),
        }
    }

    /// This page, from the line `cursor` on if it isn't empty.
    fn address(&self, cursor: &str) -> String {
        let hours = if self.hours == USUAL_WINDOW {
            ""
        } else {
            self.hours
        };
        let query = query_of(&[
            ("search", self.search),
            ("action", self.action),
            ("outcome", self.outcome),
            ("hours", hours),
            ("cursor", cursor),
        ]);
        format!("{PATH}{query}")
    }

    /// The same as our route reads it.
    fn journal(&self, cursor: &str) -> String {
        let query = query_of(&[
            ("search", self.search),
            ("action", self.action),
            ("outcome", self.outcome),
            ("sinceHours", self.hours),
            ("limit", PAGE),
            ("cursor", cursor),
        ]);
        format!("{PATH}{query}")
    }
}

fn pick(name: &str, leads_to: Picked<'_>, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href: leads_to.address(""),
        active,
    }
}

fn figures(entries: &[Entry], types: usize) -> Vec<Figure> {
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

fn groups(actions: Vec<Counted>, picked: &str) -> Vec<Group> {
    let mut groups: BTreeMap<String, Vec<ActionPick>> = BTreeMap::new();
    for Counted { action, count } in actions {
        let options = groups.entry(wording::domain(&action)).or_default();
        options.push(ActionPick {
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
fn days(entries: Vec<Entry>) -> Vec<Day> {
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
fn look(action: &str) -> (&'static str, &'static str) {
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

impl Entry {
    fn has_failed(&self) -> bool {
        self.outcome == FAILED
    }

    fn facts(&self) -> Vec<Fact> {
        let or_nothing = |value: &Option<String>| value.as_deref().unwrap_or(NOTHING).to_string();
        let outcome = if self.has_failed() {
            "cns_aud_outcome_failed"
        } else {
            "cns_aud_outcome_ok"
        };
        let kind = self.target_type.as_deref().filter(|kind| !kind.is_empty());
        let date = LocalDate::of(&self.created_at, Written::Precise, &ZONE);
        vec![
            Fact::dated("cns_aud_date", date),
            Fact::said("cns_aud_outcome", text(outcome)),
            Fact::said("cns_aud_actor", or_nothing(&self.actor_name)),
            Fact::code("cns_aud_actor_id", self.actor_id.clone()),
            Fact::said(
                "cns_aud_target",
                kind.map_or_else(|| NOTHING.to_string(), wording::target),
            ),
            Fact::code("cns_aud_target_id", or_nothing(&self.target_id)),
            Fact::code("cns_aud_ip", or_nothing(&self.ip)),
            Fact::code("cns_aud_code", self.action.clone()),
        ]
    }
}

impl Line {
    fn of(entry: Entry) -> Self {
        let (icon, tone) = look(&entry.action);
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
