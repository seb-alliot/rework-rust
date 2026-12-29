//! The appeal opened: what is contested, what was said, what was decided.
use runique::chrono::{DateTime, Utc};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    bot_answers::{Appeal, Detail, Item, Message, PastSanction, PreviousAppeal},
    shown_appeal::{status_of, type_label},
    written_answer::Answer,
};
use dashboard_frame::people::shown_members::MemberFiles;
use tools::writing::translated_texts::{date_and_time, text, text_with};

#[derive(Serialize)]
pub(super) struct ShownDetail {
    member_file: Option<String>,
    is_open: bool,
    items_title: String,
    items: Vec<ShownItem>,
    answers: Vec<Answer>,
    messages: Vec<ShownMessage>,
    waits_member: bool,
    history_title: String,
    history: Vec<ShownPast>,
    previous_title: String,
    previous: Vec<ShownPrevious>,
    decision_hint: String,
    decision: Option<Decision>,
    for_ai: ForAi,
}

/// What `ai_help` gives the model, as `BanAppeals.svelte`: in French, as its prompt.
#[derive(Serialize)]
struct ForAi {
    lines: Vec<String>,
    /// Who it cites: none leaves for the provider.
    names: Vec<String>,
}

#[derive(Serialize)]
struct ShownItem {
    id: String,
    title: String,
    meta: String,
    reason: String,
    is_gone: bool,
    outcome: String,
    outcome_tone: &'static str,
    statement: Option<String>,
    /// The verdict picked first: the one given, else « upheld ».
    picked: String,
    may_decide: bool,
    note: Option<String>,
}

#[derive(Serialize)]
struct ShownMessage {
    is_staff: bool,
    author: String,
    date: String,
    content: String,
}

#[derive(Serialize)]
struct ShownPast {
    kind: String,
    meta: String,
    reason: String,
    archived: bool,
    locked: bool,
}

#[derive(Serialize)]
struct ShownPrevious {
    date: String,
    status: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Decision {
    label: String,
    by: Option<String>,
    at: Option<String>,
    reason: Option<String>,
    delivered: bool,
}

fn outcome_of(outcome: &str) -> (String, &'static str) {
    match outcome {
        "UPHELD" => (text("ba_outcome_upheld"), "neutral"),
        "ARCHIVED" => (text("ba_outcome_archived"), "success"),
        "DELETED" => (text("ba_outcome_deleted"), "error"),
        "LOCKED" => (text("ba_outcome_locked"), "dark"),
        _ => (text("ba_outcome_pending"), "warning"),
    }
}

impl ShownDetail {
    pub(super) fn of(
        detail: Detail,
        listed: &Appeal,
        members: &MemberFiles<'_>,
        cooldown: i64,
        zone: &Tz,
    ) -> Self {
        let for_ai = ForAi::of(&detail);
        let mut appeal = detail.appeal;
        let is_open = matches!(appeal.status.as_str(), "PENDING" | "NEEDS_INFO");
        let items = appeal.sanctions.take().unwrap_or_default();
        let messages = appeal.messages.take().unwrap_or_default();
        let is_last_from_staff = messages
            .last()
            .is_none_or(|message| message.author == "staff");
        let messages = if messages.is_empty() {
            first_question(appeal.info_request.take(), appeal.info_response.take())
        } else {
            messages
                .into_iter()
                .map(|message| ShownMessage::of(message, zone))
                .collect()
        };
        Self {
            member_file: members
                .show(&listed.user_id, listed.user_tag.as_deref(), None)
                .file,
            is_open,
            items_title: titled("ba_contested_sanctions", items.len()),
            items: items
                .into_iter()
                .map(|item| ShownItem::of(item, is_open, zone))
                .collect(),
            answers: appeal
                .data
                .iter()
                .map(|(key, value)| Answer::of(key, value))
                .collect(),
            messages,
            waits_member: appeal.status == "NEEDS_INFO" && is_last_from_staff,
            history_title: titled("ba_sanction_history", detail.sanctions.len()),
            history: detail
                .sanctions
                .into_iter()
                .map(|sanction| ShownPast::of(sanction, zone))
                .collect(),
            previous_title: titled("ba_previous_appeals", detail.previous_appeals.len()),
            previous: detail
                .previous_appeals
                .into_iter()
                .map(|previous| ShownPrevious::of(&previous, zone))
                .collect(),
            decision_hint: text_with("ba_decision_hint", &[("days", &cooldown.to_string())]),
            decision: (!is_open).then(|| Decision::of(appeal, zone)),
            for_ai,
        }
    }
}

impl ForAi {
    fn of(detail: &Detail) -> Self {
        let appeal = &detail.appeal;
        let messages = appeal.messages.as_deref().unwrap_or_default();
        let day = |date: &DateTime<Utc>| date.format("%Y-%m-%d").to_string();
        let mut lines = vec![format!(
            "Appel de {}",
            appeal.user_tag.as_deref().unwrap_or("membre")
        )];
        lines.extend(
            appeal
                .data
                .iter()
                .map(|(key, value)| Answer::of(key, value).line()),
        );
        lines.extend(messages.iter().map(|message| {
            let who = if message.author == "staff" {
                "Staff"
            } else {
                "Membre"
            };
            format!("{who} : {}", message.content)
        }));
        lines.push("Sanctions :".to_string());
        lines.extend(detail.sanctions.iter().map(|sanction| {
            format!(
                "- {} du {} : {}",
                sanction.kind,
                day(&sanction.created_at),
                sanction.reason
            )
        }));
        lines.extend(detail.previous_appeals.iter().map(|previous| {
            format!(
                "Appel précédent du {} : {}",
                day(&previous.created_at),
                previous.status
            )
        }));
        let moderators = detail.sanctions.iter().map(|past| &past.moderator_tag);
        let writers = messages.iter().map(|message| &message.author_tag);
        Self {
            lines,
            names: std::iter::once(&appeal.user_tag)
                .chain(moderators)
                .chain(writers)
                .flatten()
                .cloned()
                .collect(),
        }
    }
}

fn titled(name: &str, count: usize) -> String {
    text_with(name, &[("count", &count.to_string())])
}

/// The oldest requests have no messages: their question and its answer.
fn first_question(asked: Option<String>, answered: Option<String>) -> Vec<ShownMessage> {
    let Some(question) = asked else {
        return Vec::new();
    };
    let mut messages = vec![ShownMessage {
        is_staff: true,
        author: text("ba_staff"),
        date: String::new(),
        content: question,
    }];
    messages.extend(answered.map(|answer| ShownMessage {
        is_staff: false,
        author: text("ba_member"),
        date: String::new(),
        content: answer,
    }));
    messages
}

/// « · date · moderator », after the type of a sanction.
fn dated(date: &DateTime<Utc>, moderator: Option<&str>, zone: &Tz) -> String {
    let mut meta = String::from(" · ");
    meta.push_str(&date_and_time(date, zone));
    if let Some(tag) = moderator {
        meta.push_str(" · ");
        meta.push_str(tag);
    }
    meta
}

impl ShownMessage {
    fn of(message: Message, zone: &Tz) -> Self {
        let is_staff = message.author == "staff";
        Self {
            is_staff,
            author: if is_staff {
                let tag = message.author_tag.unwrap_or_else(|| text("ba_unknown"));
                text_with("ba_staff_named", &[("tag", &tag)])
            } else {
                text("ba_member")
            },
            date: date_and_time(&message.created_at, zone),
            content: message.content,
        }
    }
}

impl ShownItem {
    fn of(item: Item, is_open: bool, zone: &Tz) -> Self {
        let (outcome, outcome_tone) = outcome_of(&item.outcome);
        Self {
            title: type_label(&item.sanction_type),
            meta: dated(
                &item.sanction_created_at,
                item.moderator_tag.as_deref(),
                zone,
            ),
            reason: item.sanction_reason,
            is_gone: item.sanction_id.is_none(),
            outcome,
            outcome_tone,
            statement: item
                .member_statement
                .filter(|statement| !statement.is_empty()),
            picked: if item.outcome == "PENDING" {
                "UPHELD".to_string()
            } else {
                item.outcome
            },
            may_decide: is_open && item.sanction_id.is_some(),
            note: item.outcome_note.filter(|note| !note.is_empty()),
            id: item.id,
        }
    }
}

impl ShownPast {
    fn of(sanction: PastSanction, zone: &Tz) -> Self {
        Self {
            kind: type_label(&sanction.kind),
            meta: dated(
                &sanction.created_at,
                sanction.moderator_tag.as_deref(),
                zone,
            ),
            reason: sanction.reason,
            archived: sanction.archived_at.is_some(),
            locked: !sanction.appealable,
        }
    }
}

impl ShownPrevious {
    fn of(previous: &PreviousAppeal, zone: &Tz) -> Self {
        let (status, tone) = status_of(&previous.status);
        Self {
            date: date_and_time(&previous.created_at, zone),
            status,
            tone,
        }
    }
}

impl Decision {
    fn of(appeal: Appeal, zone: &Tz) -> Self {
        Self {
            label: text_with(
                "ba_decision_label",
                &[("status", &status_of(&appeal.status).0)],
            ),
            by: appeal
                .decided_by_tag
                .map(|tag| text_with("ba_decided_by", &[("tag", &tag)])),
            at: appeal
                .decided_at
                .map(|at| text_with("ba_decided_at", &[("date", &date_and_time(&at, zone))])),
            reason: appeal.decision_reason.filter(|reason| !reason.is_empty()),
            delivered: appeal.dm_delivered,
        }
    }
}
