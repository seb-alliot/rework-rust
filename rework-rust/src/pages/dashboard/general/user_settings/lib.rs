//! `/dashboard/{guild_id}/userSettings`: how the member likes their dashboard,
//! and at `…/widget` the card they pin to their Discord profile. The
//! preferences live in the browser, under the keys of the Svelte dashboard:
//! the page's script shows and saves them.
mod preferences;
mod routes;
mod texts;
mod widget;
pub mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, texts},
    },
};
use preferences::Preferences;
use widget::Widget;

const TEMPLATE: &str = "pages/dashboard/general/user_settings.html";
/// What its tabs and its buttons change, for htmx.
const PART: &str = "pages/dashboard/general/_user_settings_content.html";
const PATH: &str = "/userSettings";
const WIDGET: &str = "widget";

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/general/user_settings.html` shows.
#[derive(Serialize)]
struct UserSettingsPage {
    tabs: Vec<PageTab>,
    /// One of them, the tab's.
    preferences: Option<Preferences>,
    widget: Option<Widget>,
    /// Where the forms are sent.
    here: String,
    /// Where the script saves the looks.
    api: String,
    text: Texts,
}

/// Any other tab than the widget opens the preferences.
pub async fn user_settings(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(path)| path.tab);
    show(&engine, &visit, request, tab.as_deref() == Some(WIDGET)).await
}

async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    on_widget: bool,
) -> Result<Response, Failure> {
    let Some((shell, _)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (preferences, widget) = if on_widget {
        (None, Some(Widget::read(engine, visit).await?))
    } else {
        let user_id = &visit.member.session.user_id;
        (Some(Preferences::read(&engine.db, user_id).await?), None)
    };
    let page = UserSettingsPage {
        tabs: tabs(visit.guild_id(), on_widget),
        preferences,
        widget,
        here: link_to(visit.guild_id(), PATH),
        api: format!("/api/dashboard/guilds/{}", visit.guild_id()),
        text: texts(texts::TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "settings", &page))
}

fn tabs(guild_id: &str, on_widget: bool) -> Vec<PageTab> {
    vec![
        PageTab {
            label: text("us_tab_preferences"),
            icon: "settings",
            href: link_to(guild_id, PATH),
            active: !on_widget,
        },
        PageTab {
            label: text("us_tab_widget"),
            icon: "layout",
            href: link_to(guild_id, &format!("{PATH}/{WIDGET}")),
            active: on_widget,
        },
    ]
}
