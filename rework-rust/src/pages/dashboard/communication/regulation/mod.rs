//! `/dashboard/{guild_id}/regulation`: the rules of the server, where they are
//! published, and what a newcomer goes through before getting in.
pub(crate) mod arrival;
mod articles;
mod captcha;
pub(crate) mod identity;
mod texts;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use crate::common::response::Failure;
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        emojis::Emojis,
        form_choices,
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        role_rights::RoleRights,
        translated_texts::{Texts, text, texts},
    },
};
use arrival::Arrival;
use articles::{Published, Rules};

const TEMPLATE: &str = "pages/dashboard/communication/regulation.html";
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

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/communication/regulation.html` shows.
#[derive(Serialize)]
struct RegulationPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    /// Empty for who only reads the rules.
    tabs: Vec<PageTab>,
    /// One of them, the tab's; none when the bot doesn't answer.
    rules: Option<Rules>,
    arrival: Option<Arrival>,
    access: Option<RoleRights>,
    /// For who writes the articles.
    emojis: Option<Emojis>,
    text: Texts,
}

pub async fn regulation(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let name = in_path.as_deref().unwrap_or_default();
    let Some((asked, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    // Whoever can't change the rules only reads them.
    let tab = if may_manage { asked } else { Tab::Articles };
    let access = async {
        if may_manage && !is_off {
            RoleRights::ask(&visit, MODULE).await
        } else {
            None
        }
    };
    let rules = async {
        if tab != Tab::Articles || is_off {
            return None;
        }
        let (published, channels) = tokio::join!(
            read_state::<Published>(&visit),
            form_choices::writable_channels(&visit),
        );
        Some(Rules::of(
            published?,
            &state.rules,
            channels.unwrap_or_default(),
        ))
    };
    let arrival = async {
        if tab == Tab::Arrival && !is_off {
            Some(Arrival::load(&visit, &state).await)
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
        is_off,
        modules: link_to(id, "/modules"),
        may_manage,
        tabs,
        emojis: (may_manage && rules.is_some()).then(|| Emojis::of(id)),
        rules,
        arrival,
        access: access.filter(|_| tab == Tab::Access),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "regulation", &page).await)
}
