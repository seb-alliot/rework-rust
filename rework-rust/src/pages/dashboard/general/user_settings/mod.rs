//! `/dashboard/{guild_id}/userSettings`: how the member likes their dashboard,
//! and at `…/widget` the card they pin to their Discord profile. The
//! preferences live in the browser, under the keys of the Svelte dashboard:
//! the page's script shows and saves them.
mod preferences;
mod texts;
mod widget;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};
use preferences::Preferences;
use widget::Widget;

const TEMPLATE: &str = "pages/dashboard/general/user_settings.html";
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
    text: Texts,
}

/// Any other tab than the widget opens the preferences.
pub async fn user_settings(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(path)| path.tab);
    let on_widget = tab.as_deref() == Some(WIDGET);
    let Some((shell, _)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (preferences, widget) = if on_widget {
        (None, Some(Widget::read(&engine, &visit).await?))
    } else {
        let user_id = &visit.member.session.user_id;
        (Some(Preferences::read(&engine.db, user_id).await?), None)
    };
    let page = UserSettingsPage {
        tabs: tabs(visit.guild_id(), on_widget),
        preferences,
        widget,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "settings", &page).await)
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
