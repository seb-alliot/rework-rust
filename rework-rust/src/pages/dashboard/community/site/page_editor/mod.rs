//! `/dashboard/{guild_id}/site/edit/{page_id}`, as `SitePageEditor.svelte`: a
//! page of the site (free page, wiki page, blog article) edited in a WYSIWYG
//! canvas, alone or with several.
//!
//! The page is read and drawn by `site/editor/page.js`, which asks the bot for
//! the site, the page and the catalogue as the Svelte page did. Its writes and
//! the room where several edit (`/api/site/collab/{guild_id}`, a WebSocket)
//! are the bot's.
mod texts;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use super::reasons;
use base::common::web::response::Failure;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        page::{member_visit::Visit, page_links::link_to},
        writing::translated_texts::{Texts, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/community/site_page_editor.html";
/// Its place in the menu: the page of the site.
const PATH: &str = "/site";

#[derive(Deserialize)]
pub struct InPath {
    page_id: String,
}

/// What `pages/dashboard/community/site_page_editor.html` shows.
#[derive(Serialize)]
struct PageEditor {
    api: String,
    guild_id: String,
    page_id: String,
    /// The site's page, where a page that can't be read leads back.
    hub: String,
    /// Where the editor leads back, by the kind of the page.
    back_page: String,
    back_wiki: String,
    back_blog: String,
    /// Who the other editors see at the cursor.
    member_id: String,
    member_name: String,
    /// What to say when the bot refuses a write, by its code.
    reasons: String,
    text: Texts,
}

pub async fn page_editor(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Ok(Path(InPath { page_id })) = in_path else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if page_id.is_empty() || !page_id.chars().all(is_plain) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let Some((shell, _)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let hub = link_to(id, PATH);
    let page = PageEditor {
        api: format!("/api/site-admin/{id}"),
        guild_id: id.to_string(),
        page_id,
        back_page: format!("{hub}/contenu"),
        back_wiki: format!("{hub}/wiki"),
        back_blog: format!("{hub}/blog"),
        hub,
        member_id: visit.member.session.user_id.clone(),
        member_name: visit.member.session.username.clone(),
        reasons: reasons::reasons(),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "editor", &page).await)
}
