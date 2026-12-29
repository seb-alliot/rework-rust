//! What a member wrote to Kotbo's team, in the window of the search palette
//! (`components/feedback/feedback_dialog.html`): their reports, and the conversation of the
//! one opened, where they answer.
use runique::chrono_tz::Tz;
use runique::{
    axum::http::request::Parts,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::visit::member_visit::render_page;
use base_auth::signed_in::SignedIn;
use base_bot::relay::send_to_bot;
use base_web::response::Failure;
use form_shared::settings_parts::field_text;
use forms_administration::FeedbackReply;
use guild_core::user::feedback;
use tools::{
    answers::{
        refusal_texts::refused_by_bot,
        route_answers::{path_of, read_answer, read_answer_or_why},
    },
    forms::htmx_forms::accepted,
    writing::{
        kept_texts::kept_texts,
        linked_text::{TextPart, cut_at_links},
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, text},
    },
};

const MINE: &str = "pages/feedback/_mine.html";
const REPORT: &str = "pages/feedback/_report.html";
/// Where the server writes the dates, until the browser does.
const ZONE: Tz = Tz::Europe__Paris;

const TEXTS: &[&str] = &[
    "d1_fb_download_failed",
    "d1_fb_mine_empty",
    "d1_fb_mine_load_failed",
    "d1_fb_reply_ph",
    "d1_fb_reply_send",
    "d1_fb_tab_mine",
    "d1_fb_write",
];

#[derive(Deserialize)]
struct Reports {
    feedbacks: Vec<Saved>,
}

#[derive(Deserialize)]
struct Opened {
    feedback: Saved,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    message: String,
    status: String,
    created_at: DateTime<Utc>,
    /// Of the open one only, as its files.
    #[serde(default)]
    messages: Vec<SavedMessage>,
    #[serde(default)]
    attachments: Vec<SavedFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedMessage {
    author_name: String,
    from_staff: bool,
    content: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedFile {
    id: String,
    file_name: String,
}

/// What `pages/feedback/_mine.html` shows.
#[derive(Serialize)]
struct Mine {
    is_unread: bool,
    reports: Vec<Line>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Line {
    id: String,
    status: String,
    date: LocalDate,
    message: String,
}

/// What `pages/feedback/_report.html` shows.
#[derive(Serialize)]
struct Report {
    /// Where an answer is sent.
    replies: String,
    status: String,
    message: Vec<TextPart>,
    files: Vec<File>,
    messages: Vec<Message>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct File {
    name: String,
    href: String,
}

#[derive(Serialize)]
struct Message {
    is_team: bool,
    author: String,
    date: LocalDate,
    content: Vec<TextPart>,
}

fn dated(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::NumbersAndTime, &ZONE)
}

fn status_text(status: String) -> String {
    match status.as_str() {
        "NEW" => text("d1_fb_status_NEW"),
        "ACKNOWLEDGED" => text("d1_fb_status_ACKNOWLEDGED"),
        "PLANNED" => text("d1_fb_status_PLANNED"),
        "DONE" => text("d1_fb_status_DONE"),
        "DECLINED" => text("d1_fb_status_DECLINED"),
        _ => status,
    }
}

/// `GET /feedback`
pub async fn mine(engine: Extension<AEngine>, member: SignedIn, request: Page) -> Response {
    let saved = read_answer::<Reports>(feedback::read_mine(engine, member)).await;
    let shown = Mine {
        is_unread: saved.is_none(),
        reports: saved
            .map(|saved| saved.feedbacks)
            .unwrap_or_default()
            .into_iter()
            .map(|report| Line {
                date: dated(&report.created_at),
                status: status_text(report.status),
                id: report.id,
                message: report.message,
            })
            .collect(),
        text: kept_texts(TEXTS),
    };
    render_page(request, MINE, None, "mine", &shown)
}

/// `GET /feedback/{report_id}`
pub async fn report(
    engine: Extension<AEngine>,
    member: SignedIn,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("report_id").unwrap_or_default();
    let report = read_report(engine, member, id).await?;
    Ok(render_page(request, REPORT, None, "report", &report))
}

/// `POST /feedback/{report_id}/reply`: the conversation comes back with it. The bot tells
/// the team.
pub async fn reply(
    engine: Extension<AEngine>,
    member: SignedIn,
    parts: Parts,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<FeedbackReply>(&request, FeedbackReply::NAME).await?;
    let id = request.get_path("report_id").unwrap_or_default();
    let path = format!(
        "/api/feedback/{}/messages",
        runique::urlencoding::encode(id)
    );
    let body = json!({ "content": field_text(form.forms(), "content") });
    send_to_bot(&parts, Method::POST, &path, &body)
        .await
        .map_err(refused_by_bot)?;
    let report = read_report(engine, member, id).await?;
    Ok(render_page(request, REPORT, None, "report", &report))
}

async fn read_report(
    engine: Extension<AEngine>,
    member: SignedIn,
    id: &str,
) -> Result<Report, Failure> {
    let path = path_of(json!({ "id": id }))?;
    let read = read_answer_or_why::<Opened>(feedback::read_one(engine, member, path)).await;
    let Opened { feedback: saved } = read.map_err(refused_by_bot)?;
    Ok(Report {
        replies: format!("/feedback/{}/reply", saved.id),
        status: status_text(saved.status),
        message: cut_at_links(&saved.message),
        files: saved
            .attachments
            .into_iter()
            .map(|file| File {
                href: format!("/api/feedback/{}/attachments/{}", saved.id, file.id),
                name: file.file_name,
            })
            .collect(),
        messages: saved.messages.into_iter().map(Message::from).collect(),
        text: kept_texts(TEXTS),
    })
}

impl From<SavedMessage> for Message {
    fn from(saved: SavedMessage) -> Self {
        Self {
            is_team: saved.from_staff,
            date: dated(&saved.created_at),
            content: cut_at_links(&saved.content),
            author: if saved.from_staff {
                text("d1_fb_team")
            } else {
                saved.author_name
            },
        }
    }
}
