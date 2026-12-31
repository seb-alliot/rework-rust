//! A case and what it holds, as the pages read them: every column, the sealed texts
//! opened.
use runique::prelude::Serialize;

use crate::readable_text;
use base_writing::format::IsoDate;
use entities_support::{
    wellbeing_case as case, wellbeing_case_attachment as attachment, wellbeing_case_event as event,
    wellbeing_case_note as note, wellbeing_case_task as task,
    wellbeing_reporter_message as message,
};

/// A sealed text as the cell reads it; an empty one stays as it is.
pub fn opened(text: &str, context: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        readable_text(text, context)
    }
}

/// The digest of the code of who reported it stays here: only whether there is one is said.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCase<'a> {
    id: &'a str,
    guild_id: &'a str,
    subject_user_id: Option<&'a str>,
    subject_name: String,
    title: String,
    category: &'a str,
    severity: &'a str,
    status: &'a str,
    summary: String,
    created_by_id: &'a str,
    created_by_name: &'a str,
    source: &'a str,
    ticket_id: Option<&'a str>,
    assignee_id: Option<&'a str>,
    review_at: Option<IsoDate>,
    review_reminded_at: Option<IsoDate>,
    stale_reminded_at: Option<IsoDate>,
    last_activity_at: IsoDate,
    deleted_at: Option<IsoDate>,
    deleted_by_id: Option<&'a str>,
    deleted_by_name: Option<&'a str>,
    purge_requested_by_id: Option<&'a str>,
    purge_requested_by_name: Option<&'a str>,
    purge_requested_at: Option<IsoDate>,
    purge_warned_at: Option<IsoDate>,
    has_tracking_code: bool,
    closed_reason: Option<&'a str>,
    follow_up_at: Option<IsoDate>,
    follow_up_sent_at: Option<IsoDate>,
    network_referent_id: Option<&'a str>,
    network_referent_guild_id: Option<&'a str>,
    stage: Option<&'a str>,
    tag_ids: &'a [String],
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> ShownCase<'a> {
    /// `context`: what its texts are sealed with.
    pub fn of(case: &'a case::Model, context: &str) -> Self {
        Self {
            id: &case.id,
            guild_id: &case.guild_id,
            subject_user_id: case.subject_user_id.as_deref(),
            subject_name: opened(&case.subject_name, context),
            title: opened(&case.title, context),
            category: &case.category,
            severity: &case.severity,
            status: &case.status,
            summary: opened(&case.summary, context),
            created_by_id: &case.created_by_id,
            created_by_name: &case.created_by_name,
            source: &case.source,
            ticket_id: case.ticket_id.as_deref(),
            assignee_id: case.assignee_id.as_deref(),
            review_at: case.review_at.map(IsoDate),
            review_reminded_at: case.review_reminded_at.map(IsoDate),
            stale_reminded_at: case.stale_reminded_at.map(IsoDate),
            last_activity_at: IsoDate(case.last_activity_at),
            deleted_at: case.deleted_at.map(IsoDate),
            deleted_by_id: case.deleted_by_id.as_deref(),
            deleted_by_name: case.deleted_by_name.as_deref(),
            purge_requested_by_id: case.purge_requested_by_id.as_deref(),
            purge_requested_by_name: case.purge_requested_by_name.as_deref(),
            purge_requested_at: case.purge_requested_at.map(IsoDate),
            purge_warned_at: case.purge_warned_at.map(IsoDate),
            has_tracking_code: case
                .tracking_code_hash
                .as_deref()
                .is_some_and(|hash| !hash.is_empty()),
            closed_reason: case.closed_reason.as_deref(),
            follow_up_at: case.follow_up_at.map(IsoDate),
            follow_up_sent_at: case.follow_up_sent_at.map(IsoDate),
            network_referent_id: case.network_referent_id.as_deref(),
            network_referent_guild_id: case.network_referent_guild_id.as_deref(),
            stage: case.stage.as_deref(),
            tag_ids: case.tag_ids.as_deref().unwrap_or_default(),
            created_at: IsoDate(case.created_at),
            updated_at: IsoDate(case.updated_at),
        }
    }
}

/// A line of the history of a case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    id: &'a str,
    case_id: &'a str,
    actor_id: Option<&'a str>,
    actor_name: &'a str,
    #[serde(rename = "type")]
    kind: &'a str,
    from_value: Option<&'a str>,
    to_value: Option<&'a str>,
    created_at: IsoDate,
    hash: Option<&'a str>,
}

impl<'a> From<&'a event::Model> for ShownEvent<'a> {
    fn from(event: &'a event::Model) -> Self {
        Self {
            id: &event.id,
            case_id: &event.case_id,
            actor_id: event.actor_id.as_deref(),
            actor_name: &event.actor_name,
            kind: &event.kind,
            from_value: event.from_value.as_deref(),
            to_value: event.to_value.as_deref(),
            created_at: IsoDate(event.created_at),
            hash: event.hash.as_deref(),
        }
    }
}

/// A note on a case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownNote<'a> {
    id: &'a str,
    case_id: &'a str,
    author_id: &'a str,
    author_name: &'a str,
    content: String,
    created_at: IsoDate,
    original_content: Option<String>,
    edited_at: Option<IsoDate>,
}

impl<'a> ShownNote<'a> {
    /// `context`: what its texts are sealed with.
    pub fn of(note: &'a note::Model, context: &str) -> Self {
        Self {
            id: &note.id,
            case_id: &note.case_id,
            author_id: &note.author_id,
            author_name: &note.author_name,
            content: opened(&note.content, context),
            created_at: IsoDate(note.created_at),
            original_content: note
                .original_content
                .as_deref()
                .map(|text| opened(text, context)),
            edited_at: note.edited_at.map(IsoDate),
        }
    }
}

/// A document of a case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDocument<'a> {
    id: &'a str,
    case_id: &'a str,
    label: String,
    url: String,
    added_by_id: &'a str,
    added_by_name: &'a str,
    created_at: IsoDate,
}

impl<'a> ShownDocument<'a> {
    /// `context`: what its texts are sealed with.
    pub fn of(document: &'a attachment::Model, context: &str) -> Self {
        Self {
            id: &document.id,
            case_id: &document.case_id,
            label: opened(&document.label, context),
            url: opened(&document.url, context),
            added_by_id: &document.added_by_id,
            added_by_name: &document.added_by_name,
            created_at: IsoDate(document.created_at),
        }
    }
}

/// What the cell plans to do about a case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTask<'a> {
    id: &'a str,
    case_id: &'a str,
    label: String,
    assignee_id: Option<&'a str>,
    due_at: Option<IsoDate>,
    done_at: Option<IsoDate>,
    done_by_id: Option<&'a str>,
    created_by_id: &'a str,
    created_by_name: &'a str,
    created_at: IsoDate,
}

impl<'a> ShownTask<'a> {
    /// `context`: what its texts are sealed with.
    pub fn of(task: &'a task::Model, context: &str) -> Self {
        Self {
            id: &task.id,
            case_id: &task.case_id,
            label: opened(&task.label, context),
            assignee_id: task.assignee_id.as_deref(),
            due_at: task.due_at.map(IsoDate),
            done_at: task.done_at.map(IsoDate),
            done_by_id: task.done_by_id.as_deref(),
            created_by_id: &task.created_by_id,
            created_by_name: &task.created_by_name,
            created_at: IsoDate(task.created_at),
        }
    }
}

/// A message exchanged with who reported a case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMessage<'a> {
    id: &'a str,
    case_id: &'a str,
    from_reporter: bool,
    content: String,
    author_id: Option<&'a str>,
    created_at: IsoDate,
}

impl<'a> ShownMessage<'a> {
    /// `context`: what its texts are sealed with.
    pub fn of(message: &'a message::Model, context: &str) -> Self {
        Self {
            id: &message.id,
            case_id: &message.case_id,
            from_reporter: message.from_reporter,
            content: opened(&message.content, context),
            author_id: message.author_id.as_deref(),
            created_at: IsoDate(message.created_at),
        }
    }
}
