//! `/api/feedback` and `/api/admin/feedback`: what members reported to
//! Kotbo's team, and the conversation that followed.
//!
//! Sending a report, answering and changing a status stay with the bot: each
//! of them writes to someone on Discord.
mod shown_report;

use runique::{
    axum::http::{HeaderName, header},
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};

use super::access::is_bot_admin;
use base_auth::signed_in::SignedIn;
use base_web::{request::non_empty, response::Failure};
use base_writing::format::{IsoDate, is_row_id};
use entities_kotbo_admin::{
    feedback, feedback_attachment as attachment, feedback_message as message,
};
use shown_report::{
    Attachment, Count, CountedReport, FeedbackAnswer, FeedbacksAnswer, Message, OpenedReport,
    OwnReport,
};

const STATUSES: [&str; 5] = ["NEW", "ACKNOWLEDGED", "PLANNED", "DONE", "DECLINED"];
const KINDS: [&str; 4] = ["retour", "bloquage", "suggestion", "autre"];
const MOST_OF_MINE: u64 = 50;
const MOST_FOR_ADMINS: u64 = 200;
const MOST_MESSAGES: u64 = 200;

/// `GET /api/feedback/mine`: the member's reports, the latest first, with
/// how many messages each got.
pub async fn read_mine(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let reports = feedback::Entity::find()
        .filter(feedback::Column::UserId.eq(session.user_id.as_str()))
        .order_by_desc(feedback::Column::CreatedAt)
        .limit(MOST_OF_MINE)
        .all(db)
        .await?;
    let count_of = message_counts(db, &reports).await?;
    let reports: Vec<_> = reports
        .iter()
        .map(|report| OwnReport {
            id: &report.id,
            kind: &report.kind,
            message: &report.message,
            status: &report.status,
            created_at: IsoDate(report.created_at),
            updated_at: IsoDate(report.updated_at),
            count: count_of(report),
        })
        .collect();
    Ok(Json(FeedbacksAnswer { feedbacks: reports }).into_response())
}

#[derive(Deserialize)]
pub struct ReportInPath {
    id: String,
}

/// `GET /api/feedback/{id}`: a report with its conversation, for its author
/// and Kotbo's administrators. Anyone else reads "not found": the answer
/// doesn't tell that someone else's report exists.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(ReportInPath { id }): Path<ReportInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if !is_row_id(&id) {
        return Err(not_found());
    }
    let (report, is_admin) = tokio::try_join!(
        feedback::Entity::find_by_id(id.as_str()).one(db),
        is_bot_admin(db, &session.user_id),
    )?;
    let Some(report) = report.filter(|report| is_admin || report.user_id == session.user_id) else {
        return Err(not_found());
    };
    let messages = message::Entity::find()
        .filter(message::Column::FeedbackId.eq(id.as_str()))
        .order_by_asc(message::Column::CreatedAt)
        .limit(MOST_MESSAGES)
        .all(db);
    // Their bytes stay in the database.
    let attachments = attachment::Entity::find()
        .select_only()
        .columns([
            attachment::Column::Id,
            attachment::Column::FileName,
            attachment::Column::SizeBytes,
        ])
        .filter(attachment::Column::FeedbackId.eq(id.as_str()))
        .order_by_asc(attachment::Column::CreatedAt)
        .into_tuple::<(String, String, i32)>()
        .all(db);
    let (messages, attachments) = tokio::try_join!(messages, attachments)?;
    let feedback = OpenedReport {
        report: (&report).into(),
        attachments: attachments
            .into_iter()
            .map(|(id, file_name, size_bytes)| Attachment {
                id,
                file_name,
                size_bytes,
            })
            .collect(),
        messages: messages.into_iter().map(Message::from).collect(),
    };
    Ok(Json(FeedbackAnswer { feedback }).into_response())
}

#[derive(Deserialize)]
pub struct AttachmentInPath {
    id: String,
    attachment_id: String,
}

/// `GET /api/feedback/{id}/attachments/{attachment_id}`: a file joined to a
/// report, for those who read the report. Always downloaded, never shown: an
/// HTML file must not run on the dashboard's origin.
pub async fn download_attachment(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(AttachmentInPath { id, attachment_id }): Path<AttachmentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let missing = || {
        Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.feedback_attachment_not_found"),
        )
    };
    let author = feedback::Entity::find_by_id(id.as_str())
        .select_only()
        .column(feedback::Column::UserId)
        .into_tuple::<String>()
        .one(db);
    let (author, is_admin) = tokio::try_join!(author, is_bot_admin(db, &session.user_id))?;
    if !author.is_some_and(|author| is_admin || author == session.user_id) {
        return Err(missing());
    }
    let file: Option<(String, Vec<u8>)> = attachment::Entity::find_by_id(attachment_id)
        .select_only()
        .columns([attachment::Column::FileName, attachment::Column::Data])
        .filter(attachment::Column::FeedbackId.eq(id))
        .into_tuple()
        .one(db)
        .await?;
    let (name, bytes) = file.ok_or_else(missing)?;
    let name = urlencoding::encode(&name);
    let headers: [(HeaderName, String); 4] = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename*=UTF-8''{name}"),
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
    ];
    Ok((headers, bytes).into_response())
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
    #[serde(default, rename = "type", deserialize_with = "non_empty")]
    kind: Option<String>,
}

/// `GET /api/admin/feedback?status=&type=`: every report, the latest first,
/// for Kotbo's administrators. A filter that names nothing known is ignored.
pub async fn read_all(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if !is_bot_admin(db, &session.user_id).await? {
        let why = t("api.bot_admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let mut reports = feedback::Entity::find()
        .order_by_desc(feedback::Column::CreatedAt)
        .limit(MOST_FOR_ADMINS);
    if let Some(status) = asked
        .status
        .as_deref()
        .filter(|status| STATUSES.contains(status))
    {
        reports = reports.filter(feedback::Column::Status.eq(status));
    }
    if let Some(kind) = asked.kind.as_deref().filter(|kind| KINDS.contains(kind)) {
        reports = reports.filter(feedback::Column::Kind.eq(kind));
    }
    let reports = reports.all(db).await?;
    let count_of = message_counts(db, &reports).await?;
    let reports: Vec<_> = reports
        .iter()
        .map(|report| CountedReport {
            report: report.into(),
            count: count_of(report),
        })
        .collect();
    Ok(Json(FeedbacksAnswer { feedbacks: reports }).into_response())
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.feedback_report_not_found"))
}

/// How many messages each of `reports` got.
async fn message_counts(
    db: &ADb,
    reports: &[feedback::Model],
) -> Result<impl Fn(&feedback::Model) -> Count + use<>, DbErr> {
    let counts: HashMap<String, i64> = if reports.is_empty() {
        HashMap::new()
    } else {
        let ids = reports.iter().map(|report| report.id.as_str());
        let counts: Vec<(String, i64)> = message::Entity::find()
            .select_only()
            .column(message::Column::FeedbackId)
            .column_as(message::Column::Id.count(), "count")
            .filter(message::Column::FeedbackId.is_in(ids))
            .group_by(message::Column::FeedbackId)
            .into_tuple()
            .all(db)
            .await?;
        counts.into_iter().collect()
    };
    Ok(move |report: &feedback::Model| Count {
        messages: counts.get(&report.id).copied().unwrap_or(0),
    })
}
