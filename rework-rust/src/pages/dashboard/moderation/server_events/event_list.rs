//! The events, by state.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{PATH, kinds::KINDS};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{day, number, text, text_with},
};

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Shown {
    #[default]
    All,
    Draft,
    Live,
    Done,
}

/// What `guild::events::reading::read` answers.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) events: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Event {
    id: String,
    pub(super) title: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    trigger_type: Option<String>,
    trigger_value: Option<String>,
    created_at: DateTime<Utc>,
    #[serde(rename = "_count", default)]
    counts: Counts,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Counts {
    pub(super) questions: i64,
    pub(super) ctf_challenges: i64,
    pub(super) participants: i64,
    pub(super) registrations: i64,
}

impl Counts {
    fn people(&self) -> i64 {
        self.participants + self.registrations
    }
}

#[derive(Serialize)]
pub(super) struct Content {
    total: String,
    ongoing: String,
    people: String,
    filters: Vec<StatusLink>,
    is_empty: bool,
    pub(super) events: Vec<Row>,
}

/// As `components/actions/filters.html` takes it.
#[derive(Serialize)]
struct StatusLink {
    label: String,
    href: String,
    count: usize,
    active: bool,
}

#[derive(Serialize)]
pub(super) struct Row {
    id: String,
    pub(super) title: String,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    status: String,
    status_tone: &'static str,
    detail: String,
    edit: String,
    action: Action,
    /// A tournament's own page.
    public: Option<String>,
    warning: String,
}

/// What moves the event forward.
#[derive(Serialize)]
struct Action {
    label: String,
    icon: &'static str,
    href: String,
    is_main: bool,
}

impl Shown {
    const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::All, "ev_filter_all", "all"),
        (Self::Draft, "ev_filter_draft", "draft"),
        (Self::Live, "ev_filter_live", "live"),
        (Self::Done, "ev_filter_done", "done"),
    ];

    /// What the address holds for it.
    pub(super) fn query(self) -> String {
        let shown = Self::ALL.iter().find(|(choice, ..)| *choice == self);
        shown.map_or_else(String::new, |(.., key)| format!("?status={key}"))
    }

    fn has(self, event: &Event) -> bool {
        let status = event.status.as_str();
        match self {
            Self::All => true,
            Self::Draft => status == "DRAFT",
            Self::Live => matches!(status, "PUBLISHED" | "ONGOING"),
            Self::Done => matches!(status, "COMPLETED" | "CANCELLED"),
        }
    }
}

impl Content {
    pub(super) fn of(events: &[Event], shown: Shown, guild_id: &str, zone: &Tz) -> Self {
        let count = |shown: Shown| events.iter().filter(|event| shown.has(event)).count();
        Self {
            total: events.len().to_string(),
            ongoing: count(Shown::Live).to_string(),
            people: number(events.iter().map(|event| event.counts.people()).sum()),
            filters: Shown::ALL
                .into_iter()
                .map(|(choice, label, _)| StatusLink {
                    label: text(label),
                    href: format!("{}{}", link_to(guild_id, PATH), choice.query()),
                    count: count(choice),
                    active: choice == shown,
                })
                .collect(),
            is_empty: events.is_empty(),
            events: events
                .iter()
                .filter(|event| shown.has(event))
                .map(|event| Row::of(event, guild_id, zone))
                .collect(),
        }
    }
}

impl Row {
    pub(super) fn of(event: &Event, guild_id: &str, zone: &Tz) -> Self {
        // A kind added to the bot since shows as a custom event.
        let kind = KINDS
            .iter()
            .find(|kind| kind.key == event.kind)
            .unwrap_or(&KINDS[1]);
        let (count, counted) = kind.counted;
        let (status, status_tone) = match event.status.as_str() {
            "DRAFT" => (text("ev_status_draft"), "neutral"),
            "PUBLISHED" => (text("ev_status_published"), "primary"),
            "ONGOING" => (text("ev_status_ongoing"), "success"),
            "COMPLETED" => (text("ev_status_completed"), "neutral"),
            "CANCELLED" => (text("ev_status_cancelled"), "danger"),
            other => (other.to_string(), "neutral"),
        };
        let edit = link_to(guild_id, &format!("/events/edit/{}", event.id));
        let is_tournament = event.kind == "TOURNAMENT" && event.status != "DRAFT";
        Self {
            detail: [
                text(kind.label),
                text_with(counted, &[("count", &number(count(&event.counts)))]),
                event.date(zone),
            ]
            .join(" · "),
            icon: kind.icon,
            tone: kind.tone,
            status,
            status_tone,
            action: event.next_step(guild_id, &edit),
            edit,
            public: is_tournament.then(|| format!("/{guild_id}/tournaments/{}", event.id)),
            warning: event.deletion_warning(),
            id: event.id.clone(),
            title: event.title.clone(),
        }
    }
}

impl Event {
    fn date(&self, zone: &Tz) -> String {
        let scheduled = self
            .trigger_value
            .as_ref()
            .filter(|_| self.trigger_type.as_deref() == Some("SCHEDULED"))
            .and_then(|date| date.parse::<DateTime<Utc>>().ok());
        let (name, date) = match &scheduled {
            Some(date) => ("ev_scheduled_on", date),
            None => ("ev_created_on", &self.created_at),
        };
        text_with(name, &[("date", &day(date, zone))])
    }

    /// Prepare it, run it, follow it or read it again.
    fn next_step(&self, guild_id: &str, edit: &str) -> Action {
        if self.status == "DRAFT" {
            return Action {
                label: text("ev_btn_prepare"),
                icon: "pencil",
                href: edit.to_string(),
                is_main: false,
            };
        }
        let is_over = matches!(self.status.as_str(), "COMPLETED" | "CANCELLED");
        let (label, icon) = match self.kind.as_str() {
            "TOURNAMENT" => ("ev_btn_manage_tournament", "trophy"),
            "CUSTOM" => ("ev_btn_registrations", "users"),
            _ if is_over => ("ev_btn_results", "bar-chart-2"),
            _ => ("ev_btn_control", "play"),
        };
        Action {
            label: text(label),
            icon,
            href: link_to(guild_id, &format!("/events/control/{}", self.id)),
            is_main: true,
        }
    }

    /// What is asked before deleting it.
    fn deletion_warning(&self) -> String {
        let mut lines = vec![
            text_with("ev_delete_confirm_title", &[("title", &self.title)]),
            text("ev_delete_confirm_desc"),
        ];
        let people = self.counts.people();
        if people > 0 {
            let impact = text_with("ev_delete_impact_people", &[("count", &number(people))]);
            lines.push(format!("• {impact}"));
        }
        lines.join("\n\n")
    }
}
