//! `/appeal/{guild_id}`: where a sanctioned member asks the staff to think
//! again.
mod answers;
mod page_content;
mod shown_parts;
mod texts;
pub mod writes;

use runique::{
    axum::extract::Request,
    prelude::{serde_json::from_value, *},
    utils::aliases::ADb,
};

use super::{Visitor, rendered};
use answers::Appeals;
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use frontend::link_preview;
use guild_moderation::ban_appeals::of_members;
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
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => request,
    };
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let picked = Vec::from_iter(asked.sanction);
    let page = AppealPage::read(&engine.db, guild_id, member, &picked, Done::Nothing).await;
    rendered(request, TEMPLATE, "appeal", &page).await
}

impl AppealPage {
    async fn read(
        db: &ADb,
        guild_id: String,
        member: Result<SignedIn, Response>,
        picked: &[String],
        done: Done,
    ) -> Self {
        let session = member.ok().map(|SignedIn(session)| session);
        let visitor = session.as_deref().map(Visitor::of);
        let content = appeals_of(db, &guild_id, session.as_deref())
            .await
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

/// `None` when the server takes no appeal, or can't be read for now.
async fn appeals_of(db: &ADb, guild_id: &str, member: Option<&Session>) -> Option<Appeals> {
    let shown = match of_members::shown(db, guild_id, member).await {
        Ok(shown) => shown,
        Err(Failure::Refused(..)) => return None,
        Err(error) => {
            tracing::error!(?error, guild_id, "appels du serveur non lus");
            return None;
        }
    };
    from_value(shown)
        .inspect_err(|error| tracing::error!(%error, guild_id, "appels du serveur illisibles"))
        .ok()
}
