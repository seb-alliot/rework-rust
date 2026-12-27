//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    Picked, STATUSES, TYPES,
    bot_answers::{Message, Report},
};
use administration_frame::figures::ZONE;
use tools::{
    figures::measures::PageTab,
    writing::{
        linked_text::{TextPart, cut_at_links},
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, counted, text, text_with},
    },
};

/// What `pages/administration/feedback.html` shows.
#[derive(Serialize)]
pub(super) struct FeedbackPage {
    /// Why there is no list, or not the report asked.
    pub(super) failures: Vec<String>,
    pub(super) has_list: bool,
    pub(super) statuses: Vec<PageTab>,
    pub(super) types: Vec<PageTab>,
    pub(super) lines: Vec<Line>,
    /// What the lines picked may all be given.
    pub(super) bulk_statuses: Vec<BulkStatus>,
    pub(super) panel: Option<Panel>,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Badge {
    label: String,
    tone: &'static str,
}

/// A status for every line picked. The script writes `{count}` in what is asked first.
#[derive(Serialize)]
pub(super) struct BulkStatus {
    value: &'static str,
    label: String,
    asks_one: String,
    asks_many: String,
    /// `{updated}` is read in the answer of the bot.
    changed: String,
}

#[derive(Serialize)]
pub(super) struct Line {
    id: String,
    picks: String,
    opens: String,
    pub(super) status: Badge,
    pub(super) kind: String,
    author: String,
    date: LocalDate,
    message: String,
    /// Empty without any answer.
    answers: String,
}

#[derive(Serialize)]
pub(super) struct Panel {
    id: String,
    title: String,
    pub(super) kind: String,
    message: Vec<TextPart>,
    attachments: Vec<Joined>,
    /// The page it was sent from, and the server.
    place: String,
    date: LocalDate,
    statuses: Vec<StatusPick>,
    messages: Vec<Said>,
}

/// A file joined to the report.
#[derive(Serialize)]
struct Joined {
    name: String,
    href: String,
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
    content: Vec<TextPart>,
    date: LocalDate,
}

fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Moment, &ZONE)
}

fn type_name(kind: &str) -> String {
    let known = TYPES.into_iter().find(|(value, _)| *value == kind);
    known.map_or_else(|| kind.to_string(), |(_, name)| text(name))
}

impl Badge {
    pub(super) fn of(status: &str) -> Self {
        let known = STATUSES.into_iter().find(|(value, ..)| *value == status);
        let (label, tone) = known.map_or_else(
            || (status.to_string(), "neutral"),
            |(_, name, tone)| (text(name), tone),
        );
        Self { label, tone }
    }
}

impl BulkStatus {
    pub(super) fn all() -> Vec<Self> {
        let told = text("cns_fb_bulk_told");
        let changed = text_with("admin_feedback_bulk_done", &[("count", "{updated}")]);
        STATUSES
            .into_iter()
            .map(|(value, name, _)| {
                let label = text(name);
                let ask = |question: &str| {
                    let question = text_with(question, &[("status", &label)]);
                    format!("{question}\n{told}")
                };
                Self {
                    value,
                    asks_one: ask("cns_fb_bulk_ask_one"),
                    asks_many: ask("cns_fb_bulk_ask_many"),
                    changed: changed.clone(),
                    label,
                }
            })
            .collect()
    }
}

impl Line {
    pub(super) fn of(report: Report, picked: Picked) -> Self {
        let answers = report.count.messages;
        Self {
            opens: picked.address("open", &report.id),
            status: Badge::of(&report.status),
            kind: type_name(&report.kind),
            picks: text_with("cns_fb_bulk_pick", &[("name", &report.username)]),
            author: report.username,
            date: moment(&report.created_at),
            message: report.message,
            answers: if answers > 0 {
                counted(answers, "cns_fb_answers_one", "cns_fb_answers_many")
            } else {
                String::new()
            },
            id: report.id,
        }
    }
}

impl Panel {
    pub(super) fn of(report: Report) -> Self {
        let server = report.guild_id.filter(|id| !id.is_empty());
        let server = server.map(|id| text_with("cns_fb_server", &[("id", &id)]));
        let place: Vec<String> = [Some(report.url), server].into_iter().flatten().collect();
        let status = report.status;
        Self {
            title: text_with("cns_fb_of", &[("name", &report.username)]),
            kind: type_name(&report.kind),
            message: cut_at_links(&report.message),
            attachments: report
                .attachments
                .into_iter()
                .map(|file| Joined {
                    href: format!("/api/feedback/{}/attachments/{}", report.id, file.id),
                    name: file.file_name,
                })
                .collect(),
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
    pub(super) fn of(message: Message) -> Self {
        Self {
            author: if message.from_staff {
                text_with("cns_fb_team", &[("name", &message.author_name)])
            } else {
                message.author_name
            },
            is_staff: message.from_staff,
            content: cut_at_links(&message.content),
            date: moment(&message.created_at),
        }
    }
}
