//! `/transcripts/{transcript_id}`: the record of a closed ticket, for who took
//! part in it or runs the server, through a signed link: a recent one is drawn here, an old one is a whole page
//! shown in a frame.
mod texts;

use runique::chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value};
use runique::{
    axum::{extract::Request, http::HeaderMap},
    prelude::*,
};

use super::{is_plain, rendered};
use base_auth::signed_in::SignedIn;
use frontend::link_preview;
use guild_tickets::records::{signed_transcript, transcript_access};
use tools::{
    answers::route_answers::{path_with, query_in, read_answer, read_answer_or_why},
    discord::discord_conversation::{Conversation, ShownMessage},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/transcript.html";
const JSON_FORMAT: &str = "json";

/// What the script says.
const SAID: &[&str] = &["d7_ts_show_more", "d7_ts_summary", "sev_deleted_badge"];

#[derive(Deserialize)]
pub struct InPath {
    transcript_id: String,
}

/// `/api/public/transcripts/{id}/access`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Access {
    format: Option<String>,
    signed_url: String,
}

/// What `pages/transcript.html` shows: one of `refusal`, `sign_in`, `frame`
/// and `record`.
#[derive(Serialize, Default)]
struct TranscriptPage {
    refusal: Option<String>,
    /// Where a visitor signs in, to come back here.
    sign_in: Option<String>,
    /// The signed address of an old transcript, a page of its own.
    frame: Option<String>,
    record: Option<Record>,
    said: Option<&'static Texts>,
    text: Option<&'static Texts>,
}

#[derive(Serialize)]
struct Record {
    channel: String,
    topic: Option<String>,
    /// When it was written, in ISO: the script writes the date where the
    /// browser is.
    generated_at: String,
    count: usize,
    /// The messages read again in the log after they were deleted.
    deleted: Vec<String>,
    /// Their days and times are UTC until the script writes them.
    messages: Vec<ShownMessage>,
}

pub async fn transcript(
    Path(InPath { transcript_id }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    if !is_plain(&transcript_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (mut parts, body) = request.into_parts();
    let refused = |name: &str| TranscriptPage {
        refusal: Some(text(name)),
        ..TranscriptPage::default()
    };
    let member = SignedIn::from_request_parts(&mut parts, &()).await;
    let access = read_answer_or_why::<Access>(async {
        let path = path_with("transcript_id", &transcript_id)?;
        transcript_access::read(Extension(engine.clone()), path, member).await
    });
    let mut shown = match access.await.map_err(|refusal| refusal.status) {
        Err(StatusCode::UNAUTHORIZED) => TranscriptPage {
            sign_in: Some(format!(
                "/api/auth/discord/login?returnTo=/transcripts/{transcript_id}"
            )),
            ..TranscriptPage::default()
        },
        Err(StatusCode::FORBIDDEN) => refused("d7_ts_no_access"),
        Err(StatusCode::NOT_FOUND) => refused("d7_ts_not_found"),
        Err(_) => refused("d7_ts_load_fail"),
        Ok(access) if access.format.as_deref() == Some(JSON_FORMAT) => {
            let kept = read_answer::<Value>(async {
                let path = path_with("transcript_id", &transcript_id)?;
                let signed = query_in(&access.signed_url)?;
                signed_transcript::read(Extension(engine), path, signed, HeaderMap::new()).await
            });
            match kept.await.and_then(Record::of) {
                Some(record) => TranscriptPage {
                    record: Some(record),
                    ..TranscriptPage::default()
                },
                None => refused("d7_ts_load_error"),
            }
        }
        Ok(access) => TranscriptPage {
            frame: Some(access.signed_url),
            ..TranscriptPage::default()
        },
    };
    shown.said = Some(kept_texts(SAID));
    shown.text = Some(kept_texts(texts::TEXTS));
    rendered(
        Request::from_parts(parts, body),
        TEMPLATE,
        "transcript",
        &shown,
    )
    .await
}

impl Record {
    /// `kept`: a `TranscriptDataV1` of the bot, a conversation with its
    /// channel beside it; `None` when it can't be read.
    fn of(kept: Value) -> Option<Self> {
        let words = |value: &Value| value.as_str().map(str::to_string);
        let channel = &kept["channel"];
        let deleted = kept["deletedMessageIds"]
            .as_array()
            .map(|ids| ids.iter().filter_map(words).collect())
            .unwrap_or_default();
        let name = words(&channel["name"]).unwrap_or_default();
        let topic = words(&channel["topic"]).filter(|topic| !topic.is_empty());
        let generated_at = words(&kept["generatedAt"]).unwrap_or_default();
        let conversation: Conversation = serde_json::from_value(kept).ok()?;
        let messages = conversation.shown(&Tz::UTC);
        Some(Self {
            channel: name,
            topic,
            generated_at,
            count: messages.len(),
            deleted,
            messages,
        })
    }
}
