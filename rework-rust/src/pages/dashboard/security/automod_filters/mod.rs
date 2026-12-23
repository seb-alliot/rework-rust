//! `/dashboard/{guild_id}/security/filters/{tab}`: the filters of `/automod`, as
//! `AutoMod.svelte`. The bot's filters are at the address of the filters
//! themselves; `discord`, `security` and `exceptions` are the other tabs that
//! save `/automod`. The tabs of other pages are their own (`filter_tabs.rs`).
mod cards;
mod texts;

use runique::prelude::*;

use self::cards::{Offered, Tab};
use super::{
    filter_tabs::{FILTERS, filter_tabs},
    settings_cards::{self, Config},
};
use crate::common::response::Failure;
use crate::guild::automod;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, keeping},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/automod_filters.html";
const MODULE: &str = "automod";

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// `/automod`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Config,
    #[serde(default)]
    is_owner: bool,
}

/// What `pages/dashboard/security/automod_filters.html` shows.
#[derive(Serialize)]
struct FiltersPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    tab: Tab,
}

pub async fn automod_filters<PathRejection>(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let tab = match in_path.ok().and_then(|Path(InPath { tab })| tab).as_deref() {
        None => "",
        Some("discord") => "discord",
        Some("security") => "security",
        Some("exceptions") => "exceptions",
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let (shell, answer, channels, places, roles) = tokio::join!(
        page_frame::load(&engine, &visit.member, FILTERS),
        read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
        form_choices::text_channels(&visit),
        form_choices::categories_and_channels(&visit),
        form_choices::roles(&visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = answer.map(|answer| {
        let config = answer.config;
        let saved = |name: &str| {
            config
                .get(name)
                .and_then(|value| value.as_str())
                .map(str::to_string)
        };
        let channels = keeping(
            channels.unwrap_or_default(),
            &[&saved("adminLockNotifyChannelId")],
            "",
        );
        let offered = Offered {
            channels: &channels,
            places: places.as_deref().unwrap_or_default(),
            roles: roles.as_deref().unwrap_or_default(),
            is_owner: answer.is_owner,
            simulator: link_to(id, "/security/filters/simulator"),
            admin_requests: link_to(id, "/security/sanctions/admin-approval"),
            anti_raid: link_to(id, "/security/anti-raid"),
        };
        let mut shown = match tab {
            "discord" => cards::discord(&config, &offered),
            "security" => cards::security(&config, &offered),
            "exceptions" => cards::exceptions(&config, &offered),
            _ => cards::bot(&config, &offered),
        };
        for column in shown.cards() {
            settings_cards::settle(column, &config);
        }
        Content {
            may_manage,
            tab: shown,
        }
    });
    let page = FiltersPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, tab),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "filters", &page).await)
}
