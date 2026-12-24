//! An appeal in the list, and the one opened.
use chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use super::bot_answers::{Appeal, Detail};
use pages_core::dashboard::shared::{
    people::shown_members::MemberFiles,
    writing::translated_texts::{date_and_time, text, text_with},
};

#[derive(Serialize)]
pub(super) struct ShownAppeal {
    pub(super) id: String,
    pub(super) name: String,
    initial: String,
    avatar: Option<String>,
    meta: String,
    pub(super) status: String,
    status_tone: &'static str,
    /// Opens it, or closes it when it is open.
    href: String,
    detail: Option<ShownDetail>,
}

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
struct Answer {
    label: String,
    value: String,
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

pub(super) fn type_label(kind: &str) -> String {
    match kind {
        "WARN" => text("ba_type_warn"),
        "KICK" => text("ba_type_kick"),
        "TIMEOUT" => text("ba_type_timeout"),
        "TEMP_BAN" => text("ba_type_temp_ban"),
        "BAN" => text("ba_type_ban"),
        "SOFTBAN" => text("ba_type_softban"),
        other => other.to_string(),
    }
}

/// The text of a status, and its tone.
fn status_of(status: &str) -> (String, &'static str) {
    match status {
        "NEEDS_INFO" => (text("ba_status_needs_info"), "info"),
        "ACCEPTED" => (text("ba_status_accepted"), "success"),
        "DENIED" => (text("ba_status_denied"), "error"),
        "DENIED_PERMANENT" => (text("ba_status_denied_permanent"), "dark"),
        _ => (text("ba_status_pending"), "warning"),
    }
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

pub(super) fn show_appeal(
    appeal: Appeal,
    href: String,
    is_opened: bool,
    detail: Option<ShownDetail>,
    zone: &Tz,
) -> ShownAppeal {
    let name = appeal
        .user_tag
        .clone()
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| appeal.user_id.clone());
    let mut meta = date_and_time(&appeal.created_at, zone);
    if let Some(items) = appeal.sanctions.as_ref().filter(|items| !items.is_empty()) {
        meta.push_str(&format!(
            " · {}",
            text_with("ba_contested_count", &[("count", &items.len().to_string())])
        ));
    }
    if let Some(reason) = &appeal.ban_reason {
        meta.push_str(&format!(" · {} {reason}", text("ba_ban_label")));
    }
    let (status, status_tone) = status_of(&appeal.status);
    ShownAppeal {
        href: if is_opened {
            href
        } else {
            format!("{href}{}", urlencoding::encode(&appeal.id))
        },
        initial: appeal
            .user_tag
            .as_deref()
            .unwrap_or("?")
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        avatar: appeal.avatar.as_ref().map(|avatar| {
            format!(
                "https://cdn.discordapp.com/avatars/{}/{avatar}.png?size=64",
                appeal.user_id
            )
        }),
        id: appeal.id,
        name,
        meta,
        status,
        status_tone,
        detail,
    }
}

pub(super) fn show_detail(
    detail: Detail,
    listed: &Appeal,
    members: &MemberFiles<'_>,
    cooldown: i64,
    zone: &Tz,
) -> ShownDetail {
    let appeal = detail.appeal;
    let is_open = matches!(appeal.status.as_str(), "PENDING" | "NEEDS_INFO");
    let items = appeal.sanctions.unwrap_or_default();
    let messages = appeal.messages.unwrap_or_default();
    let mut shown_messages: Vec<ShownMessage> = messages
        .iter()
        .map(|message| ShownMessage {
            is_staff: message.author == "staff",
            author: if message.author == "staff" {
                text_with(
                    "ba_staff_named",
                    &[(
                        "tag",
                        message.author_tag.as_deref().unwrap_or(&text("ba_unknown")),
                    )],
                )
            } else {
                text("ba_member")
            },
            date: date_and_time(&message.created_at, zone),
            content: message.content.clone(),
        })
        .collect();
    // The oldest requests have no messages: their question and its answer.
    if shown_messages.is_empty()
        && let Some(question) = &appeal.info_request
    {
        shown_messages.push(ShownMessage {
            is_staff: true,
            author: text("ba_staff"),
            date: String::new(),
            content: question.clone(),
        });
        if let Some(answer) = &appeal.info_response {
            shown_messages.push(ShownMessage {
                is_staff: false,
                author: text("ba_member"),
                date: String::new(),
                content: answer.clone(),
            });
        }
    }
    let waits_member = appeal.status == "NEEDS_INFO"
        && messages
            .last()
            .is_none_or(|message| message.author == "staff");
    ShownDetail {
        member_file: members
            .show(&listed.user_id, listed.user_tag.as_deref(), None)
            .file,
        is_open,
        items_title: text_with(
            "ba_contested_sanctions",
            &[("count", &items.len().to_string())],
        ),
        items: items
            .into_iter()
            .map(|item| {
                let (outcome, outcome_tone) = outcome_of(&item.outcome);
                let mut meta = format!(" · {}", date_and_time(&item.sanction_created_at, zone));
                if let Some(tag) = &item.moderator_tag {
                    meta.push_str(&format!(" · {tag}"));
                }
                ShownItem {
                    title: type_label(&item.sanction_type),
                    meta,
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
                        item.outcome.clone()
                    },
                    may_decide: is_open && item.sanction_id.is_some(),
                    note: item.outcome_note.filter(|note| !note.is_empty()),
                    id: item.id,
                }
            })
            .collect(),
        answers: appeal
            .data
            .iter()
            .map(|(key, value)| {
                let label = key.strip_prefix("appeal_").unwrap_or(key).replace('_', " ");
                let value = match value {
                    Value::Array(values) => values
                        .iter()
                        .map(answer_text)
                        .collect::<Vec<_>>()
                        .join(", "),
                    other => answer_text(other),
                };
                Answer { label, value }
            })
            .collect(),
        messages: shown_messages,
        waits_member,
        history_title: text_with(
            "ba_sanction_history",
            &[("count", &detail.sanctions.len().to_string())],
        ),
        history: detail
            .sanctions
            .into_iter()
            .map(|sanction| {
                let mut meta = format!(" · {}", date_and_time(&sanction.created_at, zone));
                if let Some(tag) = &sanction.moderator_tag {
                    meta.push_str(&format!(" · {tag}"));
                }
                ShownPast {
                    kind: type_label(&sanction.kind),
                    meta,
                    reason: sanction.reason,
                    archived: sanction.archived_at.is_some(),
                    locked: !sanction.appealable,
                }
            })
            .collect(),
        previous_title: text_with(
            "ba_previous_appeals",
            &[("count", &detail.previous_appeals.len().to_string())],
        ),
        previous: detail
            .previous_appeals
            .into_iter()
            .map(|previous| {
                let (status, tone) = status_of(&previous.status);
                ShownPrevious {
                    date: date_and_time(&previous.created_at, zone),
                    status,
                    tone,
                }
            })
            .collect(),
        decision_hint: text_with("ba_decision_hint", &[("days", &cooldown.to_string())]),
        decision: (!is_open).then(|| Decision {
            label: text_with(
                "ba_decision_label",
                &[("status", &status_of(&appeal.status).0)],
            ),
            by: appeal
                .decided_by_tag
                .as_ref()
                .map(|tag| text_with("ba_decided_by", &[("tag", tag)])),
            at: appeal
                .decided_at
                .as_ref()
                .map(|at| text_with("ba_decided_at", &[("date", &date_and_time(at, zone))])),
            reason: appeal
                .decision_reason
                .clone()
                .filter(|reason| !reason.is_empty()),
            delivered: appeal.dm_delivered,
        }),
    }
}

/// A value of an answer, as `String(value)` writes it.
fn answer_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}
