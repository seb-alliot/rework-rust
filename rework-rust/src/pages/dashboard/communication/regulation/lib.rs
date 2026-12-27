//! `/dashboard/{guild_id}/regulation`: the rules of the server, where they are
//! published, and what a newcomer goes through before getting in.
pub mod arrival;
mod articles;
mod captcha;
pub mod identity;
pub mod identity_writes;
mod routes;
mod texts;
mod writes;

pub use routes::routes;
use runique::{http::request::Request as Page, prelude::*};

use arrival::Arrival;
use articles::{Published, Rules};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::role_rights::RoleRights,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use state_answer::read_state;
use tools::{
    discord::emojis::Emojis,
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};
pub use writes::{
    add_article, change_article, check_identity, choose_channel, choose_role, deploy_identity,
    order_articles, publish, save_article, save_captcha, switch_acceptance,
};

const TEMPLATE: &str = "pages/dashboard/communication/regulation.html";
/// What the tabs and the forms change, for htmx.
const PART: &str = "pages/dashboard/communication/_regulation_content.html";
/// What they read the page under.
const NAME: &str = "regulation";
const PATH: &str = "/regulation";
const MODULE: &str = "regulation";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Articles,
    Arrival,
    Access,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 3] = [
        (Self::Articles, "", "regulation_tab_articles", "list"),
        (
            Self::Arrival,
            "verification",
            "regulation_tab_verification",
            "shield-check",
        ),
        (Self::Access, "acces", "regulation_tab_access", "key"),
    ];
}

/// What `pages/dashboard/communication/regulation.html` shows, and its part.
#[derive(Serialize)]
struct RegulationPage {
    /// The page, where its forms are sent.
    address: String,
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    /// Empty for who only reads the rules.
    tabs: Vec<PageTab>,
    /// One of them, the tab's; none when the bot doesn't answer.
    rules: Option<Rules>,
    arrival: Option<Arrival>,
    access: Option<RoleRights>,
    /// For who writes the articles.
    emojis: Option<Emojis>,
    text: &'static Texts,
}

pub async fn regulation(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = request.get_path("tab").unwrap_or_default().to_string();
    Box::pin(show(&engine, &visit, request, &tab)).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &str,
) -> Result<Response, Failure> {
    let Some((asked, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == tab) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    // Whoever can't change the rules only reads them.
    let tab = if may_manage { asked } else { Tab::Articles };
    let access = async {
        if may_manage && !is_off {
            RoleRights::ask(visit, MODULE).await
        } else {
            None
        }
    };
    let rules = async {
        if tab != Tab::Articles || is_off {
            return None;
        }
        let (published, channels) = tokio::join!(
            read_state::<Published>(visit),
            server_choices::writable_channels(visit),
        );
        Some(Rules::of(
            published?,
            &state.rules,
            channels.unwrap_or_default(),
        ))
    };
    let arrival = async {
        if tab == Tab::Arrival && !is_off {
            Some(Arrival::load(visit, &state).await)
        } else {
            None
        }
    };
    let (access, rules, arrival) = tokio::join!(access, rules, arrival);
    let tabs = Tab::ALL
        .into_iter()
        .filter(|(each, ..)| may_manage && (*each != Tab::Access || access.is_some()))
        .map(|(each, name, label, icon)| PageTab {
            label: text(label),
            icon,
            href: link_to(id, format!("{PATH}/{name}").trim_end_matches('/')),
            active: each == tab,
        })
        .collect();
    let page = RegulationPage {
        address: link_to(id, PATH),
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage,
        tabs,
        // Their dialog stays there from one tab to another.
        emojis: (may_manage && !is_off).then(|| Emojis::of(id)),
        rules,
        arrival,
        access: access.filter(|_| tab == Tab::Access),
        text: kept_texts(texts::TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, NAME, &page))
}
