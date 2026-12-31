//! `/sanction-evidence/{file_id}`: a file attached to a sanction report, on a page of its
//! own, or in a dialog of the report that asks for it with htmx. It is read
//! through a signed link: by the staff of its server, or by whoever holds a link they share.
mod texts;

use runique::{
    axum::extract::{Query, Request},
    prelude::*,
    translation::current_lang,
};

use crate::rendered;
use base_auth::signed_in::SignedIn;
use base_web::custom_domain::dashboard_url;
use frontend::link_preview;
use guild_moderation::written_reports::evidence_access;
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::is_from_htmx,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const PAGE: &str = "pages/evidence_file.html";
const DIALOG: &str = "pages/_evidence_file_dialog.html";
const KILO: f64 = 1e3;
const MEGA: f64 = 1e6;

#[derive(Deserialize)]
pub struct InPath {
    file_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    /// What a shared link carries.
    share: Option<String>,
}

/// `/api/public/sanction-evidence/{id}/access`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Access {
    signed_url: String,
    file_name: String,
    mime_type: String,
    size: f64,
    /// For the staff only.
    share: Option<String>,
}

#[derive(Serialize)]
struct EvidencePage {
    file: Evidence,
    text: &'static Texts,
}

/// What `components/sanctions/evidence_viewer.html` shows.
#[derive(Serialize, Default)]
struct Evidence {
    /// Where a visitor signs in, to come back here.
    login_href: Option<String>,
    error: Option<String>,
    name: String,
    details: String,
    href: String,
    shows: &'static str,
    share: Option<String>,
}

pub async fn evidence_file(
    Path(InPath { file_id }): Path<InPath>,
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if file_id.is_empty() || !file_id.chars().all(is_plain) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (mut parts, body) = request.into_parts();
    let member = SignedIn::from_request_parts(&mut parts, &()).await;
    let access = read_answer_or_why::<Access>(async {
        let share = Query(evidence_access::Asked { share: asked.share });
        let path = path_with("file_id", &file_id)?;
        evidence_access::read(Extension(engine), path, share, member).await
    });
    let refused = |name: &str| Evidence {
        error: Some(text(name)),
        ..Evidence::default()
    };
    let file = match access.await {
        Ok(access) => Evidence::of(access, &file_id),
        Err(refusal) if refusal.status == StatusCode::UNAUTHORIZED => Evidence {
            login_href: Some(format!(
                "/api/auth/discord/login?returnTo=/sanction-evidence/{file_id}"
            )),
            ..Evidence::default()
        },
        Err(refusal) if refusal.status == StatusCode::GATEWAY_TIMEOUT => refused("sef_err_fetch"),
        Err(_) => refused("sef_err_load"),
    };
    let shown = EvidencePage {
        file,
        text: kept_texts(texts::TEXTS),
    };
    let template = if is_from_htmx(&parts.headers) {
        DIALOG
    } else {
        PAGE
    };
    rendered(
        Request::from_parts(parts, body),
        template,
        "evidence",
        &shown,
    )
    .await
}

impl Evidence {
    fn of(access: Access, file_id: &str) -> Self {
        let kind = access.mime_type.as_str();
        let shows = if kind.starts_with("image/") {
            "image"
        } else if kind.starts_with("video/") {
            "video"
        } else if kind == "application/pdf" {
            "pdf"
        } else {
            ""
        };
        let format = kind.split('/').nth(1).unwrap_or_default().to_uppercase();
        let details = [format, written_size(access.size)]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        Self {
            name: if access.file_name.is_empty() {
                text("sef_default_name")
            } else {
                access.file_name
            },
            details,
            href: access.signed_url,
            shows,
            share: access.share.map(|share| {
                format!(
                    "{}/sanction-evidence/{file_id}?share={share}",
                    dashboard_url()
                )
            }),
            ..Self::default()
        }
    }
}

/// `1,2 Mo` or `1.2 MB`, as `Intl` writes it; empty without a size.
fn written_size(bytes: f64) -> String {
    if bytes <= 0.0 {
        return String::new();
    }
    let is_french = current_lang().code() == "fr";
    let (count, unit) = match (bytes < MEGA, is_french) {
        (true, true) => (bytes / KILO, "ko"),
        (true, false) => (bytes / KILO, "kB"),
        (false, true) => (bytes / MEGA, "Mo"),
        (false, false) => (bytes / MEGA, "MB"),
    };
    let mut count = format!("{count:.1}");
    if let Some(whole) = count.strip_suffix(".0") {
        count = whole.to_string();
    }
    if is_french {
        count = count.replace('.', ",");
    }
    format!("{count}\u{a0}{unit}")
}
