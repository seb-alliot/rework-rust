//! `/dashboard/{guild_id}/staff-server`: the server of the staff tied to this
//! one, the roles copied between both. `?link=` opens one. Htmx asks the same address
//! for a window: `?new=1` ties another, `?mapping=` pairs two roles of a tie.
mod links;
mod routes;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_staff_server::{self as staff_server, linked_servers};
use links::{Card, Form, Link, MappingForm};
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;
pub use writes::{
    add_mapping, change_setting, link_server, remove_link, remove_mapping, sync_roles,
};

const TEMPLATE: &str = "pages/dashboard/integrations/staff_servers.html";

/// What the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_staff_servers_content.html";

/// What opens over the page, for htmx.
const WINDOW: &str = "pages/dashboard/integrations/_staff_server_window.html";

/// What they read the page under.
const NAME: &str = "staff_server";

/// What the windows read theirs under.
const WINDOW_NAME: &str = "window";

const PATH: &str = "/staff-server";

const MODULE: &str = "staff_server";

const TEXTS: &[&str] = &[
    "common_add",
    "common_delete",
    "common_error_occurred",
    "common_none",
    "common_reason_no_permission",
    "common_refresh",
    "staff_server_cross_notifs_desc",
    "staff_server_cross_notifs_heading",
    "staff_server_details_tooltip",
    "staff_server_empty_desc",
    "staff_server_empty_title",
    "staff_server_field_recruitment_category",
    "staff_server_hint_recruitment_category",
    "staff_server_link_btn",
    "staff_server_mappings_heading",
    "staff_server_no_mappings_desc",
    "staff_server_page_desc",
    "staff_server_page_title",
    "staff_server_sync_tooltip",
    "staff_server_toggle_onboarding_desc",
    "staff_server_toggle_onboarding_title",
    "staff_server_toggle_recruitment_desc",
    "staff_server_toggle_recruitment_title",
    "staff_server_toggle_separate_pages_desc",
    "staff_server_toggle_separate_pages_title",
];

/// Those of the windows.
const WINDOW_TEXTS: &[&str] = &[
    "common_close",
    "common_none",
    "common_select",
    "staff_server_add_mapping_submit",
    "staff_server_field_main_log",
    "staff_server_field_main_role",
    "staff_server_field_simple_role",
    "staff_server_field_staff_guild_id",
    "staff_server_field_staff_role_id",
    "staff_server_field_sync_mode",
    "staff_server_hint_bot_present",
    "staff_server_link_submit",
    "staff_server_modal_create_title",
    "staff_server_modal_mapping_title",
];

/// What the address asks for.
#[derive(Default)]
struct Asked {
    link: Option<String>,
}

impl Asked {
    fn by(request: &Page) -> Self {
        Self {
            link: request.get_query("link").map(str::to_string),
        }
    }

    /// The open link, kept by what changes the page; empty for none.
    fn query(&self) -> String {
        let link = self.link.as_deref();
        link.map(|link| format!("?link={}", runique::urlencoding::encode(link)))
            .unwrap_or_default()
    }
}

/// What `pages/dashboard/integrations/_staff_servers_content.html` shows.
#[derive(Serialize)]
struct StaffServerPage {
    may_manage: bool,
    is_off: bool,
    module: PageModule,
    address: String,
    /// What the address asks of the open link: `?link=…`, or nothing.
    open: String,
    /// `None` when the bot doesn't answer.
    links: Option<Vec<Card>>,
    count: String,
    /// Drawn beside what the form asked for, in place of the one of the page.
    is_beside: bool,
    text: &'static Texts,
}

/// What `pages/dashboard/integrations/_staff_server_window.html` shows: one of both.
#[derive(Default, Serialize)]
struct Window {
    form: Option<Form>,
    mapping: Option<MappingForm>,
    text: Option<&'static Texts>,
}

pub async fn staff_server(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    let mapped = request.get_query("mapping").map(str::to_string);
    if is_part && (mapped.is_some() || request.get_query("new").is_some()) {
        return asked_window(&engine, &visit, request, mapped.as_deref()).await;
    }
    let asked = Asked::by(&request);
    let Some((shell, page)) = load(&engine, &visit, &asked, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(request, template, shell.as_ref(), NAME, &page))
}

/// The window that ties a server, or the one that pairs two roles of the tie `mapped`.
async fn asked_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    mapped: Option<&str>,
) -> Result<Response, Failure> {
    let Some(state) = page_frame::load_state(engine, &visit.member).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !state.may_configure(MODULE) {
        let why = text("common_reason_no_permission");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let mut window = Window {
        text: Some(kept_texts(WINDOW_TEXTS)),
        ..Window::default()
    };
    let page = link_to(visit.guild_id(), PATH);
    if let Some(link) = mapped {
        let link = runique::urlencoding::encode(link);
        window.mapping = Some(MappingForm {
            // The tie stays open behind it.
            address: format!("{page}/{link}/mappings?link={link}"),
            roles: server_choices::roles(visit).await.unwrap_or_default(),
        });
    } else {
        window.form = Some(Form::blank(visit, page).await);
    }
    Ok(render_page(request, WINDOW, None, WINDOW_NAME, &window))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, StaffServerPage)>, Failure> {
    let (shell, links) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, headers),
        read_answer::<Vec<Link>>(linked_servers::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let id = visit.guild_id();
    let mut page = StaffServerPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        address: link_to(id, PATH),
        open: asked.query(),
        count: text_with(
            "staff_server_linked_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: None,
        is_beside: false,
        text: kept_texts(TEXTS),
    };
    if let Some(links) = links {
        let mut cards = Vec::with_capacity(links.len());
        for link in links {
            let is_open = asked.link.as_ref() == Some(&link.id);
            cards.push(link.shown(visit, is_open).await);
        }
        page.links = Some(cards);
    }
    Ok(Some((shell, page)))
}
