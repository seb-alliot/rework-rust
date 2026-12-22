//! `GET /api/public/transcripts/{transcript_id}`: the record of a closed
//! ticket, read through a link signed for an hour. An old one is a whole
//! page the dashboard frames; a recent one is data it draws itself.
use runique::{
    axum::http::{HeaderMap, header},
    prelude::*,
    translation::t,
};

use super::transcripts::is_transcript_id;
use crate::{
    common::{
        response::Failure,
        signed_links::{end_of, framed_by_dashboard},
    },
    entities::transcript::{Column, Entity},
};

const JSON_FORMAT: &str = "json";
/// A browser keeps a transcript as long as its link lasts, an hour at most.
const LONGEST_KEPT: i64 = 3600;

/// The pages written before the avatars had a picture of their own gave them
/// Discord's blue as a background, which shows around a transparent one.
static OLD_AVATAR_BACKGROUND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\.avatar\s*\{[^}]*?)background-color:\s*#5865F2;\s*")
        .expect("the pattern of the old avatars is valid")
});

#[derive(Deserialize)]
pub struct TranscriptInPath {
    transcript_id: String,
}

#[derive(Deserialize)]
pub struct Signed {
    #[serde(default)]
    sig: String,
    #[serde(default)]
    expires: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// `GET /api/public/transcripts/{transcript_id}?expires=&sig=`. Runique
/// compresses the answer for a browser that takes it.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(TranscriptInPath { transcript_id }): Path<TranscriptInPath>,
    Query(signed): Query<Signed>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    if !is_transcript_id(&transcript_id) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.transcript_id_invalid",
        ));
    }
    if signed.sig.is_empty() || signed.expires.is_empty() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.transcript_link_unsigned",
        ));
    }
    let payload = |end: i64| format!("{transcript_id}:{end}");
    let Some(end) = end_of(&signed.expires, &signed.sig, payload) else {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.transcript_link_invalid",
        ));
    };
    let kept = (end - Utc::now().timestamp()).clamp(0, LONGEST_KEPT);
    let kept = format!("private, max-age={kept}");

    let db = &engine.db;
    let format: Option<String> = Entity::find_by_id(transcript_id.as_str())
        .select_only()
        .column(Column::Format)
        .into_tuple()
        .one(db)
        .await?;
    let Some(format) = format else {
        return Err(refused(StatusCode::NOT_FOUND, "api.transcript_not_found"));
    };
    // The end of the tag changes when what is served changes.
    let is_json = format == JSON_FORMAT;
    let tag = if is_json {
        format!("\"transcript-{transcript_id}-json-v1\"")
    } else {
        format!("\"transcript-{transcript_id}-v2\"")
    };
    let already_held = headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|held| held.as_bytes() == tag.as_bytes());
    if already_held {
        let unchanged = [(header::ETAG, tag), (header::CACHE_CONTROL, kept)];
        return Ok((StatusCode::NOT_MODIFIED, unchanged).into_response());
    }

    let content: Option<(Option<String>, Option<serde_json::Value>)> =
        Entity::find_by_id(transcript_id.as_str())
            .select_only()
            .columns([Column::Html, Column::Data])
            .into_tuple()
            .one(db)
            .await?;
    let Some((html, data)) = content else {
        return Err(refused(StatusCode::NOT_FOUND, "api.transcript_not_found"));
    };
    let kept_as = [(header::ETAG, tag), (header::CACHE_CONTROL, kept)];
    if is_json {
        // Read by the dashboard's own page, which draws the messages.
        let body = data.unwrap_or_default().to_string();
        let kind = [(header::CONTENT_TYPE, "application/json; charset=utf-8")];
        return Ok((kept_as, kind, body).into_response());
    }
    let Some(html) = html.filter(|html| !html.is_empty()) else {
        return Err(refused(StatusCode::NOT_FOUND, "api.transcript_not_found"));
    };
    let page = OLD_AVATAR_BACKGROUND.replace(&html, "${1}").into_owned();
    let kind = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    Ok(framed_by_dashboard((kept_as, kind, page).into_response()))
}
