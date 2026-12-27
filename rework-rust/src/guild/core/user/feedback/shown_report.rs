//! A report as it is sent to who reads it.
use runique::prelude::*;

use base_writing::format::IsoDate;
use entities_kotbo_admin::{feedback, feedback_message as message};

#[derive(Serialize)]
pub(super) struct FeedbacksAnswer<Report> {
    pub(super) feedbacks: Vec<Report>,
}

/// A report as its author lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OwnReport<'a> {
    pub(super) id: &'a str,
    #[serde(rename = "type")]
    pub(super) kind: &'a str,
    pub(super) message: &'a str,
    pub(super) status: &'a str,
    pub(super) created_at: IsoDate,
    pub(super) updated_at: IsoDate,
    #[serde(rename = "_count")]
    pub(super) count: Count,
}

/// A report as Kotbo's administrators list it.
#[derive(Serialize)]
pub(super) struct CountedReport<'a> {
    #[serde(flatten)]
    pub(super) report: Report<'a>,
    #[serde(rename = "_count")]
    pub(super) count: Count,
}

#[derive(Serialize)]
pub(super) struct Count {
    pub(super) messages: i64,
}

/// All a report says.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report<'a> {
    pub(super) id: &'a str,
    pub(super) user_id: &'a str,
    pub(super) username: &'a str,
    #[serde(rename = "type")]
    pub(super) kind: &'a str,
    pub(super) message: &'a str,
    pub(super) url: &'a str,
    pub(super) guild_id: Option<&'a str>,
    pub(super) status: &'a str,
    pub(super) created_at: IsoDate,
    pub(super) updated_at: IsoDate,
}

impl<'a> From<&'a feedback::Model> for Report<'a> {
    fn from(report: &'a feedback::Model) -> Self {
        Self {
            id: &report.id,
            user_id: &report.user_id,
            username: &report.username,
            kind: &report.kind,
            message: &report.message,
            url: &report.url,
            guild_id: report.guild_id.as_deref(),
            status: &report.status,
            created_at: IsoDate(report.created_at),
            updated_at: IsoDate(report.updated_at),
        }
    }
}

#[derive(Serialize)]
pub(super) struct FeedbackAnswer<'a> {
    pub(super) feedback: OpenedReport<'a>,
}

/// A report with its files and its conversation.
#[derive(Serialize)]
pub(super) struct OpenedReport<'a> {
    #[serde(flatten)]
    pub(super) report: Report<'a>,
    pub(super) attachments: Vec<Attachment>,
    pub(super) messages: Vec<Message>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Attachment {
    pub(super) id: String,
    pub(super) file_name: String,
    pub(super) size_bytes: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) id: String,
    pub(super) feedback_id: String,
    pub(super) author_id: String,
    pub(super) author_name: String,
    pub(super) from_staff: bool,
    pub(super) content: String,
    pub(super) created_at: IsoDate,
}

impl From<message::Model> for Message {
    fn from(message: message::Model) -> Self {
        Self {
            id: message.id,
            feedback_id: message.feedback_id,
            author_id: message.author_id,
            author_name: message.author_name,
            from_staff: message.from_staff,
            content: message.content,
            created_at: IsoDate(message.created_at),
        }
    }
}
