//! `/appeal/{guild_id}`: where a sanctioned member asks the staff to think
//! again. The bot says what they may contest, and takes their appeal.
mod bot_answers;
mod page_content;
mod shown_parts;
mod texts;
pub mod writes;

use runique::{
    axum::{extract::Request, http::request::Parts},
    prelude::*,
};

use super::{Visitor, rendered};
use base_auth::signed_in::SignedIn;
use base_bot::relay::read_from_bot;
use base_writing::format::is_discord_id;
use bot_answers::Appeals;
use frontend::link_preview;
use page_content::{Content, Done};
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text_with},
};

const TEMPLATE: &str = "pages/public_appeal.html";

/// What the script says.
const SAID: &[&str] = &[
    "pa_field_required",
    "pa_select_sanction",
    "pa_send_error",
    "pa_sending",
    "pa_server_unreachable",
    "pa_submit_error",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
}

/// `?sanction=`: the message of a sanction links here with it.
#[derive(Deserialize)]
pub struct Asked {
    sanction: Option<String>,
}

/// What `pages/public_appeal.html` shows, and its part drawn again.
#[derive(Serialize)]
struct AppealPage {
    guild_id: String,
    title: String,
    visitor: Option<Visitor>,
    sign_in: String,
    /// `None` when the server takes no appeal.
    content: Option<Content>,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn public_appeal(
    Path(InPath { guild_id }): Path<InPath>,
    Query(asked): Query<Asked>,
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
    let (parts, body) = request.into_parts();
    let picked = Vec::from_iter(asked.sanction);
    let page = AppealPage::read(&parts, guild_id, member, &picked, Done::Nothing).await;
    rendered(Request::from_parts(parts, body), TEMPLATE, "appeal", &page).await
}

impl AppealPage {
    async fn read(
        parts: &Parts,
        guild_id: String,
        member: Result<SignedIn, Response>,
        picked: &[String],
        done: Done,
    ) -> Self {
        let visitor = member.ok().map(|SignedIn(session)| Visitor::of(&session));
        let path = format!("/api/public/appeal/{guild_id}");
        let appeals = read_from_bot::<Appeals>(parts, &path).await;
        let content = appeals
            .ok()
            .map(|appeals| Content::of(appeals, visitor.as_ref(), picked, done));
        Self {
            title: content.as_ref().map_or_else(
                || text_with("pa_head_title", &[("server", "Kotbo")]),
                Content::title,
            ),
            sign_in: format!("/api/auth/discord/login?returnTo=/appeal/{guild_id}"),
            guild_id,
            visitor,
            content,
            said: kept_texts(SAID),
            text: kept_texts(texts::TEXTS),
        }
    }
}
