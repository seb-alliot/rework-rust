//! `/dashboard/{guild_id}/roles/{role_id}`: the sheet of a role of Discord, as
//! `RoleModal.svelte`: who holds it and what the journal says of it, then under
//! `/permissions` what it allows. `sheet_window.js` shows it over the other pages.
mod page_texts;
mod role_card;
mod routes;
mod shown_role;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use self::{
    page_texts::TEXTS,
    role_card::RoleCard,
    shown_role::{Opened, Rail, ShownPermission, Summary},
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use tools::{
    figures::measures::PageTab,
    page::page_links::home_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/role_sheet.html";
/// The page of the logs, and its place in the menu.
const LOGS: &str = "/logs";
const LOGS_SECTION: &str = "logs";
const MEMBERS: &str = "/members";
/// Where the roles of the staff are set.
const ROLES_PAGE: &str = "/staff-management/roles";

#[derive(Deserialize)]
pub struct InPath {
    role_id: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Summary,
    Permissions,
}

/// What `pages/dashboard/moderation/role_sheet.html` shows.
#[derive(Serialize)]
struct RolePage {
    role: Rail,
    /// Empty when the role can't be shown.
    tabs: Vec<PageTab>,
    /// One of the two, by the section.
    summary: Option<Summary>,
    permissions: Option<Vec<ShownPermission>>,
    text: &'static Texts,
}

type RoleInPath = Result<Path<InPath>, PathRejection>;

pub async fn role_summary(
    Extension(engine): Extension<AEngine>,
    in_path: RoleInPath,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, in_path, &visit, request, Section::Summary).await
}

pub async fn role_permissions(
    Extension(engine): Extension<AEngine>,
    in_path: RoleInPath,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, in_path, &visit, request, Section::Permissions).await
}

async fn show(
    engine: &AEngine,
    in_path: RoleInPath,
    visit: &Visit,
    request: Page,
    section: Section,
) -> Result<Response, Failure> {
    let role_id = match in_path {
        Ok(Path(InPath { role_id })) if is_discord_id(&role_id) => role_id,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let (shell, zone, card) = tokio::join!(
        page_frame::load(engine, &visit.member, LOGS),
        visit.timezone(engine),
        RoleCard::ask(visit, &role_id),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let files = MemberFiles::of(visit, &state);
    let may_view = visit.member.access.can_manage_settings() || state.may_view(LOGS_SECTION);
    let opened = Opened {
        visit,
        files: &files,
        zone: &zone,
        opens_logs: may_view && !state.is_off(LOGS_SECTION),
    };
    let card = card.as_ref();
    let page = RolePage {
        role: card.map_or_else(|| opened.rail_of_none(), |card| opened.rail(card)),
        tabs: card
            .map(|_| tabs(visit.guild_id(), &role_id, section))
            .unwrap_or_default(),
        summary: card
            .filter(|_| section == Section::Summary)
            .map(|card| opened.summary(card)),
        permissions: card
            .filter(|_| section == Section::Permissions)
            .map(Opened::permissions),
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, TEMPLATE, Some(&shell), "page", &page))
}

fn tabs(guild_id: &str, role_id: &str, opened: Section) -> Vec<PageTab> {
    let here = format!("{}/roles/{role_id}", home_of(guild_id));
    let permissions = format!("{here}/permissions");
    [
        (Section::Summary, "chd_tab_summary", here),
        (Section::Permissions, "lgj_role_permissions", permissions),
    ]
    .into_iter()
    .map(|(section, label, href)| PageTab {
        label: text(label),
        icon: "",
        href,
        active: section == opened,
    })
    .collect()
}
