//! `/dashboard/{guild_id}/events`: the server's quizzes, tournaments and other
//! events. One is edited in `event_editor`, and run in `event_control`.
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::common::response::Failure;
use crate::entities::event::EventType;
use crate::formulaires::events::NewEvent;
use crate::guild::events;
use crate::pages::dashboard::moderation::answers::from_bot;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{check_action, is_from_htmx, leaving_for, refused, why_refused},
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/server_events.html";
/// What the filters and the removal of an event change, for htmx.
const PART: &str = "pages/dashboard/moderation/_server_events_content.html";
const PATH: &str = "/events";

const TEXTS: &[&str] = &[
    "ev_btn_delete",
    "ev_btn_edit",
    "ev_create_first",
    "ev_filter_all",
    "ev_filter_empty",
    "ev_filter_label",
    "ev_list_title",
    "ev_new_event",
    "ev_no_event_desc",
    "ev_no_event_title",
    "ev_ongoing_events",
    "ev_page_desc",
    "ev_page_title",
    "ev_participations_registrations",
    "ev_select_type_desc",
    "ev_select_type_title",
    "ev_total_events",
    "home_no_data",
    "sbx_close",
    "tn_open_public",
];

/// A kind of event the member may create.
struct Kind {
    key: &'static str,
    icon: &'static str,
    tone: &'static str,
    label: &'static str,
    tag: &'static str,
    description: &'static str,
    /// The title of a new one.
    title: &'static str,
    /// What the list counts, and its text.
    counted: (fn(&Counts) -> i64, &'static str),
}

static KINDS: [Kind; 6] = [
    Kind {
        key: "TOURNAMENT",
        icon: "trophy",
        tone: "warning",
        label: "ev_type_tournament",
        tag: "ev_tournament_tag",
        description: "ev_tournament_desc",
        title: "ev_new_tournament",
        counted: (|counts| counts.registrations, "ev_count_registrations"),
    },
    Kind {
        key: "CUSTOM",
        icon: "calendar",
        tone: "neutral",
        label: "ev_type_custom",
        tag: "ev_custom_tag",
        description: "ev_custom_desc",
        title: "ev_new_event",
        counted: (|counts| counts.registrations, "ev_count_registrations"),
    },
    Kind {
        key: "QUIZ",
        icon: "help-circle",
        tone: "primary",
        label: "ev_type_quiz",
        tag: "ev_quiz_tag",
        description: "ev_quiz_desc",
        title: "ev_new_quiz",
        counted: (|counts| counts.questions, "ev_count_questions"),
    },
    Kind {
        key: "CTF",
        icon: "flag",
        tone: "success",
        label: "ev_type_ctf",
        tag: "ev_ctf_tag",
        description: "ev_ctf_desc",
        title: "ev_new_ctf",
        counted: (|counts| counts.ctf_challenges, "ev_count_challenges"),
    },
    Kind {
        key: "ADVENT",
        icon: "gift",
        tone: "danger",
        label: "ev_type_advent",
        tag: "ev_advent_tag",
        description: "ev_advent_desc",
        title: "ev_type_advent",
        counted: (|counts| counts.participants, "ev_count_participants"),
    },
    Kind {
        key: "EGG_HUNT",
        icon: "sparkles",
        tone: "warning",
        label: "ev_type_egg_hunt",
        tag: "ev_egg_hunt_tag",
        description: "ev_egg_hunt_desc",
        title: "ev_type_egg_hunt",
        counted: (|counts| counts.participants, "ev_count_participants"),
    },
];

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shown {
    #[default]
    All,
    Draft,
    Live,
    Done,
}

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    status: Shown,
}

/// What `guild::events::reading::read` answers.
#[derive(Deserialize)]
struct Answer {
    events: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    title: String,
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
struct Counts {
    questions: i64,
    ctf_challenges: i64,
    participants: i64,
    registrations: i64,
}

impl Counts {
    fn people(&self) -> i64 {
        self.participants + self.registrations
    }
}

/// What `pages/dashboard/moderation/server_events.html` shows.
#[derive(Serialize)]
struct EventsPage {
    address: String,
    /// The filter, as the buttons add it to their address.
    query: String,
    /// `None` when the events can't be read.
    content: Option<Content>,
    /// Empty for who can't create one.
    kinds: Vec<KindCard>,
    /// A kind, sent by its button.
    form: NewEvent,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    total: String,
    ongoing: String,
    people: String,
    filters: Vec<StatusLink>,
    is_empty: bool,
    events: Vec<Row>,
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
struct Row {
    id: String,
    title: String,
    icon: &'static str,
    tone: &'static str,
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

#[derive(Serialize)]
struct KindCard {
    key: &'static str,
    icon: &'static str,
    tone: &'static str,
    label: String,
    tag: String,
    description: String,
}

pub async fn events(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(Asked { status: shown }) = asked.unwrap_or_default();
    show(&engine, &visit, request, shown).await
}

/// `POST /events`: a new draft of the kind picked, which opens in its editor.
pub async fn create_event(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let created =
        match ValidationForm::try_form(request.form::<NewEvent>(NewEvent::NAME), &request).await {
            Err(form) => Err(why_refused(form.forms())),
            Ok(form) => {
                let kind = form.kind().unwrap_or(EventType::Custom);
                let title = KINDS.iter().find(|shown| shown.key == kind.db_value());
                let title = text(title.map_or("ev_new_event", |kind| kind.title));
                events::creation::add_draft(&engine, &visit.member, kind, &title).await
            }
        };
    match created {
        Ok(event) => {
            let editor = link_to(id, &format!("/events/edit/{event}"));
            Ok(leaving_for(&request, &editor))
        }
        Err(why) => Ok(refused(&request, why, &link_to(id, PATH)).await),
    }
}

/// `POST /events/{event_id}/delete`. The bot does it: it takes its messages off
/// Discord too.
pub async fn delete_event(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Query(Asked { status: shown }) = asked.unwrap_or_default();
    let page = format!("{}{}", link_to(visit.guild_id(), PATH), shown.query());
    let event = request.get_path("event_id").unwrap_or_default();
    let path = format!("{PATH}/{}", urlencoding::encode(event));
    if let Err(refusal) = visit.send_to_bot(Method::DELETE, &path, &json!({})).await {
        return Ok(refused(&request, from_bot(refusal), &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&page).into_response());
    }
    show(&engine, &visit, request, shown).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    shown: Shown,
) -> Result<Response, Failure> {
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(events::reading::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let access = visit.member.access;
    let may_manage =
        access.can_manage_settings() || access.can_moderate() || state.may_configure("events");
    let id = visit.guild_id();
    let page = EventsPage {
        content: answer.map(|answer| Content::of(&answer.events, shown, id, &zone)),
        kinds: KINDS
            .iter()
            .filter(|_| may_manage)
            .map(KindCard::of)
            .collect(),
        address: link_to(id, PATH),
        query: shown.query(),
        form: request.form(NewEvent::NAME),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "events", &page))
}

impl Shown {
    const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::All, "ev_filter_all", "all"),
        (Self::Draft, "ev_filter_draft", "draft"),
        (Self::Live, "ev_filter_live", "live"),
        (Self::Done, "ev_filter_done", "done"),
    ];

    /// What the address holds for it.
    fn query(self) -> String {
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
    fn of(events: &[Event], shown: Shown, guild_id: &str, zone: &Tz) -> Self {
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
    fn of(event: &Event, guild_id: &str, zone: &Tz) -> Self {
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

impl KindCard {
    fn of(kind: &Kind) -> Self {
        Self {
            key: kind.key,
            icon: kind.icon,
            tone: kind.tone,
            label: text(kind.label),
            tag: text(kind.tag),
            description: text(kind.description),
        }
    }
}
