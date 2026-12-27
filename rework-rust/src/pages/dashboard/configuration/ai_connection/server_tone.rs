//! How the server talks: the card above the keys.
use runique::{http::request::Request as Page, prelude::*, success};

use super::{address_of, texts::TEXTS};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use guild_mcp_keys::{self as mcp_keys, formulaires::ServerTone};
use tools::{
    forms::htmx_forms::{is_from_htmx, refused, saved_form, why_refused},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TONE_PART: &str = "pages/dashboard/configuration/_ai_connection_tone.html";

/// What `_ai_connection_tone.html` shows, alone.
#[derive(Serialize)]
struct SavedTone {
    address: String,
    tone_text: String,
    longest_tone: u32,
    tone: ServerTone,
    text: &'static Texts,
}

/// `POST /mcp-settings/tone`.
pub async fn save_tone(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let address = address_of(&visit);
    if let Err(failure) = mcp_keys::may_make(&engine.db, &visit.member).await {
        return Ok(refused(&request, failure, &address).await);
    }
    let form = request.form::<ServerTone>(ServerTone::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Box::pin(form.save(&engine.db)).await,
        Err(form) => Err(form),
    };
    let tone = match sent {
        Ok(tone) => tone,
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &address).await),
    };
    forget_server_at_once(&engine, visit.guild_id()).await;
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("mcp_tone_saved"));
        return Ok(Redirect::to(&address).into_response());
    }
    let saved = SavedTone {
        address,
        tone_text: tone.text().to_string(),
        longest_tone: ServerTone::LONGEST,
        tone,
        text: kept_texts(TEXTS),
    };
    let part = render_page(request, TONE_PART, None, "connection", &saved);
    Ok(saved_form(part))
}

/// What the server saved; empty for who can't read it, as the keys are.
pub(super) async fn saved_tone(engine: &AEngine, visit: &Visit) -> String {
    mcp_keys::tone(&engine.db, &visit.member)
        .await
        .unwrap_or_default()
}
