//! `/admin/feedback`: what the members reported from the dashboard, as
//! `admin/Feedback.svelte`. `?open=` shows one beside the list, with its
//! conversation; its author is told of every status and answer.
use runique::prelude::*;

use super::{console::Console, figures::ZONE, visit::Visit};
use crate::{
    pages::dashboard::shared::{
        local_dates::{LocalDate, Written},
        measures::PageTab,
        page_links::query_of,
        route_answers::{path_with, query_in, read_long_answer_or_say},
        translated_texts::{Texts, counted, text, text_with, texts},
    },
    user::feedback as reports,
};

const TEMPLATE: &str = "pages/administration/feedback.html";
const PATH: &str = "/admin/feedback";
/// How far a report went: its text and its tone.
const STATUSES: [(&str, &str, &str); 5] = [
    ("NEW", "cns_fb_status_new", "info"),
    ("ACKNOWLEDGED", "cns_fb_status_acknowledged", "primary"),
    ("PLANNED", "cns_fb_status_planned", "warning"),
    ("DONE", "cns_fb_status_done", "success"),
    ("DECLINED", "cns_fb_status_declined", "neutral"),
];
const TYPES: [(&str, &str); 4] = [
    ("retour", "cns_fb_type_opinion"),
    ("bloquage", "cns_fb_type_bug"),
    ("suggestion", "cns_fb_type_suggestion"),
    ("autre", "cns_fb_type_other"),
];

const TEXTS: &[&str] = &[
    "cns_fb_none",
    "cns_fb_none_about",
    "cns_fb_reply",
    "cns_fb_reply_hint",
    "cns_fb_reply_label",
    "cns_fb_reply_none",
    "cns_fb_reply_ph",
    "cns_fb_status",
    "cns_fb_status_label",
    "cns_fb_type",
    "cns_refresh",
    "common_close",
    "toast_reply_sent",
];

#[derive(Deserialize)]
pub struct Asked {
    status: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    /// The report shown beside the list.
    open: Option<String>,
}

/// What of the list is shown: empty for everything.
#[derive(Clone, Copy)]
struct Picked {
    status: &'static str,
    kind: &'static str,
}

#[derive(Deserialize)]
struct Reports {
    feedbacks: Vec<Report>,
}

#[derive(Deserialize)]
struct Opened {
    feedback: Report,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    username: String,
    #[serde(rename = "type")]
    kind: String,
    message: String,
    url: String,
    guild_id: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    /// In the list only.
    #[serde(default, rename = "_count")]
    count: Count,
    /// Of the open one only.
    #[serde(default)]
    messages: Vec<Message>,
}

#[derive(Default, Deserialize)]
struct Count {
    messages: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    author_name: String,
    from_staff: bool,
    content: String,
    created_at: DateTime<Utc>,
}

/// What `pages/administration/feedback.html` shows.
#[derive(Serialize)]
struct FeedbackPage {
    /// Why there is no list, or not the report asked.
    failures: Vec<String>,
    has_list: bool,
    statuses: Vec<PageTab>,
    types: Vec<PageTab>,
    lines: Vec<Line>,
    panel: Option<Panel>,
    text: Texts,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Line {
    opens: String,
    status: Badge,
    kind: String,
    author: String,
    date: LocalDate,
    message: String,
    /// Empty without any answer.
    answers: String,
}

#[derive(Serialize)]
struct Panel {
    id: String,
    title: String,
    kind: String,
    message: String,
    /// The page it was sent from, and the server.
    place: String,
    date: LocalDate,
    statuses: Vec<StatusPick>,
    messages: Vec<Said>,
}

#[derive(Serialize)]
struct StatusPick {
    value: &'static str,
    label: String,
    is_current: bool,
    /// Said once picked.
    changed: String,
}

#[derive(Serialize)]
struct Said {
    author: String,
    is_staff: bool,
    content: String,
    date: LocalDate,
}

pub async fn feedback(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let list = async {
        let query = query_in(&picked.address("", ""))?;
        reports::read_all(visit.engine(), visit.signed_in(), query).await
    };
    let open = asked.open.filter(|id| !id.is_empty());
    let (list, open) = tokio::join!(read_long_answer_or_say::<Reports>(list), async {
        let id = open?;
        let report = async {
            reports::read_one(visit.engine(), visit.signed_in(), path_with("id", &id)?).await
        };
        Some(read_long_answer_or_say::<Opened>(report).await)
    });
    let mut failures = Vec::new();
    let has_list = list.is_ok();
    let lines = match list {
        Ok(list) => list.feedbacks,
        Err(why) => {
            failures.push(why);
            Vec::new()
        }
    };
    let panel = match open {
        Some(Ok(opened)) => Some(Panel::of(opened.feedback)),
        Some(Err(why)) => {
            failures.push(why);
            None
        }
        None => None,
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_fb_desc"));
    let page = FeedbackPage {
        failures,
        has_list,
        statuses: picked.statuses(),
        types: picked.types(),
        lines: lines
            .into_iter()
            .map(|report| Line::of(report, picked))
            .collect(),
        panel,
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "feedback", &page).await
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        let status = asked.status.as_deref();
        let kind = asked.kind.as_deref();
        Self {
            status: STATUSES
                .into_iter()
                .map(|(value, ..)| value)
                .find(|value| Some(*value) == status)
                .unwrap_or_default(),
            kind: TYPES
                .into_iter()
                .map(|(value, _)| value)
                .find(|value| Some(*value) == kind)
                .unwrap_or_default(),
        }
    }

    /// This list, with something more in its address if `value` isn't empty.
    fn address(self, name: &str, value: &str) -> String {
        let query = query_of(&[("status", self.status), ("type", self.kind), (name, value)]);
        format!("{PATH}{query}")
    }

    fn statuses(self) -> Vec<PageTab> {
        [("", "cns_filter_all")]
            .into_iter()
            .chain(STATUSES.into_iter().map(|(value, name, _)| (value, name)))
            .map(|(status, name)| pick(name, Self { status, ..self }, status == self.status))
            .collect()
    }

    fn types(self) -> Vec<PageTab> {
        [("", "cns_filter_all")]
            .into_iter()
            .chain(TYPES)
            .map(|(kind, name)| pick(name, Self { kind, ..self }, kind == self.kind))
            .collect()
    }
}

fn pick(name: &str, leads_to: Picked, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href: leads_to.address("", ""),
        active,
    }
}

fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Moment, &ZONE)
}

fn type_name(kind: &str) -> String {
    let known = TYPES.into_iter().find(|(value, _)| *value == kind);
    known.map_or_else(|| kind.to_string(), |(_, name)| text(name))
}

impl Badge {
    fn of(status: &str) -> Self {
        let known = STATUSES.into_iter().find(|(value, ..)| *value == status);
        let (label, tone) = known.map_or_else(
            || (status.to_string(), "neutral"),
            |(_, name, tone)| (text(name), tone),
        );
        Self { label, tone }
    }
}

impl Line {
    fn of(report: Report, picked: Picked) -> Self {
        let answers = report.count.messages;
        Self {
            opens: picked.address("open", &report.id),
            status: Badge::of(&report.status),
            kind: type_name(&report.kind),
            author: report.username,
            date: moment(&report.created_at),
            message: report.message,
            answers: if answers > 0 {
                counted(answers, "cns_fb_answers_one", "cns_fb_answers_many")
            } else {
                String::new()
            },
        }
    }
}

impl Panel {
    fn of(report: Report) -> Self {
        let server = report.guild_id.filter(|id| !id.is_empty());
        let server = server.map(|id| text_with("cns_fb_server", &[("id", &id)]));
        let place: Vec<String> = [Some(report.url), server].into_iter().flatten().collect();
        let status = report.status;
        Self {
            title: text_with("cns_fb_of", &[("name", &report.username)]),
            kind: type_name(&report.kind),
            message: report.message,
            place: place.join(" · "),
            date: moment(&report.created_at),
            statuses: STATUSES
                .into_iter()
                .map(|(value, name, _)| {
                    let label = text(name);
                    StatusPick {
                        value,
                        is_current: value == status,
                        changed: text_with("toast_status_changed", &[("label", &label)]),
                        label,
                    }
                })
                .collect(),
            messages: report.messages.into_iter().map(Said::of).collect(),
            id: report.id,
        }
    }
}

impl Said {
    fn of(message: Message) -> Self {
        Self {
            author: if message.from_staff {
                text_with("cns_fb_team", &[("name", &message.author_name)])
            } else {
                message.author_name
            },
            is_staff: message.from_staff,
            content: message.content,
            date: moment(&message.created_at),
        }
    }
}
