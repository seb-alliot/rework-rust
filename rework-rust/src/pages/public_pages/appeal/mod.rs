//! `/appeal/{guild_id}`: where a sanctioned member asks the staff to think
//! again. Its script reads what the member may contest at
//! `/api/public/appeal/{guild_id}`, which is still the bot's, and sends the
//! appeal there.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use super::{Visitor, rendered};
use base_auth::signed_in::SignedIn;
use base_writing::format::is_discord_id;
use frontend::link_preview;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const TEMPLATE: &str = "pages/public_appeal.html";

/// What the script says.
const SAID: &[&str] = &[
    "pa_accepted_on",
    "pa_ban_confirmed",
    "pa_ban_confirmed_reason",
    "pa_denied_recently_desc",
    "pa_denied_recently_desc_reason",
    "pa_field_required",
    "pa_head_title",
    "pa_logged_in_as",
    "pa_max_sanctions",
    "pa_pending_desc",
    "pa_pending_desc_dated",
    "pa_pick_sanctions_desc",
    "pa_reason",
    "pa_sanctions_found",
    "pa_select",
    "pa_select_sanction",
    "pa_send_error",
    "pa_send_response",
    "pa_sending",
    "pa_sent_desc",
    "pa_server_unreachable",
    "pa_staff",
    "pa_statement_placeholder",
    "pa_submit",
    "pa_submit_error",
    "pa_you",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
}

/// What `pages/public_appeal.html` shows.
#[derive(Serialize)]
struct AppealPage {
    guild_id: String,
    visitor: Option<Visitor>,
    sign_in: String,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn public_appeal(
    Path(InPath { guild_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let shown = AppealPage {
        sign_in: format!("/api/auth/discord/login?returnTo=/appeal/{guild_id}"),
        guild_id,
        visitor: member.ok().map(|SignedIn(session)| Visitor::of(&session)),
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "appeal", &shown).await
}
