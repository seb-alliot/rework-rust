//! `/dashboard/{guild_id}/social-networks`: the channels, streamers, repositories
//! and models whose news the bot announces. A tab for each network; the follow
//! written goes in a window, which htmx asks for (`?new=1`, `?edit={id}`).
mod follows;
mod networks;
mod routes;
mod window;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Overview},
        page_module::PageModule,
    },
    visit::member_visit::{Visit, render_page},
};
use follows::{Known, List, follows_address, follows_of};
use networks::{GITHUB, HUGGING_FACE, NETWORKS, Network, network_in};
use tools::{
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};
use window::show_window;

pub use self::writes::{save_follow, unfollow};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/communication/social_networks.html";

/// What the tabs, the window and the buttons change, for htmx.
const PART: &str = "pages/dashboard/communication/_social_networks_content.html";

/// The window a follow is written in.
const WINDOW: &str = "pages/dashboard/communication/_social_networks_window.html";

const PATH: &str = "/social-networks";

const MODULE: &str = "social_networks";

const TEXTS: &[&str] = &[
    "common_edit",
    "common_error_occurred",
    "common_reason_no_permission",
    "social_announcer_off_desc",
    "social_banner_link_text",
    "social_empty_hint",
    "social_page_desc",
    "social_page_title",
    "social_unfollow_tooltip",
];

/// What `pages/dashboard/communication/social_networks.html` shows, and its part.
#[derive(Serialize)]
struct SocialPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// Said when the module that announces this network is off.
    announcer_off: Option<String>,
    may_manage: bool,
    address: String,
    /// Where the follows are saved.
    follows: String,
    /// `None` when the bot doesn't answer.
    list: Option<List>,
    text: &'static Texts,
}

pub async fn social_networks(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(network) = network_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_part = is_from_htmx(&request.headers);
    let edited = request.get_query("edit").map(str::to_string);
    if is_part && (edited.is_some() || request.get_query("new").is_some()) {
        return show_window(&engine, &visit, request, network, edited.as_deref()).await;
    }
    show(&engine, &visit, request, network).await
}

fn may_manage(visit: &Visit, state: &Overview) -> bool {
    visit.member.access.can_manage_settings() || state.may_configure(MODULE)
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    network: &'static Network,
) -> Result<Response, Failure> {
    let (shell, follows, known) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        follows_of(visit, network),
        Known::of(visit, network),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = SocialPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        tabs: NETWORKS
            .iter()
            .map(|each| PageTab {
                label: text(each.tab),
                icon: each.icon,
                href: link_to(id, &each.path()),
                active: each.name == network.name,
            })
            .collect(),
        announcer_off: network
            .announcer
            .filter(|_| state.is_off(network.name))
            .map(|name| text_with("social_announcer_off_title", &[("network", name)])),
        may_manage: may_manage(visit, &state),
        address: link_to(id, &network.path()),
        follows: follows_address(visit, network),
        list: follows.as_deref().map(|follows| known.list(follows)),
        text: kept_texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "social", &page))
}
