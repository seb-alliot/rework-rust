//! What the page shows of what is asked.
use runique::prelude::*;

use super::{Asked, DIRECTORY, PATH, Tab, here, staff::Rights, tab_content::Content, texts::TEXTS};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    people::shown_members::MemberFiles,
    visit::member_visit::Visit,
};
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

/// What `pages/dashboard/staff/staff_management.html` shows.
#[derive(Serialize)]
pub(super) struct StaffPage {
    is_off: bool,
    module: PageModule,
    /// The member sees none of it.
    is_closed: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// `/dashboard/{guild_id}/staff-management`, where the forms are sent.
    pub(super) here: String,
    api: String,
    pub(super) text: &'static Texts,
}

/// `None` for a server the database doesn't know.
pub(super) async fn page_of(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    asked: &Asked,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, StaffPage)>, Failure> {
    let path = format!("{PATH}/{}", tab.name());
    let (shell, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, &path, headers),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let rights = Rights::of(visit, &state);
    let is_off = state.is_off(DIRECTORY);
    let is_closed = !rights.sees(tab);
    let content = if is_off || is_closed {
        None
    } else {
        let files = MemberFiles::of(visit, &state);
        Box::pin(Content::load(visit, rights, &files, &zone, tab, asked)).await
    };
    let page = StaffPage {
        is_off,
        module: PageModule::of(&state, visit.guild_id(), DIRECTORY, PATH),
        is_closed,
        content,
        here: here(visit.guild_id()),
        api: format!("/api/dashboard/guilds/{}/staff", visit.guild_id()),
        text: kept_texts(TEXTS),
    };
    Ok(Some((shell, page)))
}
