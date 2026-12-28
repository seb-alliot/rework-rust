//! What the page shows of what is asked.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value as Json, *},
};

use super::{
    Asked, MODULE, PART, PATH, TEMPLATE, catalogue, past_drops::read_history, texts::TEXTS,
};
use crate::{
    global_form::GlobalForm,
    history::History,
    kind_form::{KindForm, Known, SHOWN},
    saved::{Answer, Economy, Global, Kind},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Shell},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices::{roles, text_channels},
    },
};
use guild_drops::{self as drops, formulaires::SHARED_PART};
use guild_economy as economy;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// As `components/actions/tabs.html` takes it.
#[derive(Serialize)]
struct Tab {
    id: &'static str,
    label: String,
    icon: &'static str,
}

#[derive(Serialize)]
struct Version {
    global: Global,
    kinds: Vec<Kind>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    is_on: bool,
    is_rpg_on: bool,
    announcement: Option<Json>,
}

/// The settings, when the bot gives them.
#[derive(Serialize)]
struct Settings {
    /// What the bot holds: the page opens again when it changes.
    version: Version,
    /// What the script reads beside the fields.
    state: State,
    /// Claims given up this week, if any.
    abandoned: Option<String>,
    /// The module is on, but its own switch says otherwise.
    is_paused: bool,
    global: GlobalForm,
    kinds: Vec<KindForm>,
    history: History,
}

/// What `pages/dashboard/leveling/_drops_content.html` shows.
#[derive(Serialize)]
pub(super) struct DropsPage {
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    here: String,
    /// The same with the kind the history shows.
    address: String,
    /// The question asked before edits are lost.
    unsaved: String,
    tabs: Vec<Tab>,
    /// `None` when the bot doesn't answer.
    settings: Option<Settings>,
    text: &'static Texts,
}

/// The page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(engine, visit, asked, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "drops",
        &page,
    ))
}

/// `None` for a server the database doesn't know.
pub(super) async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, DropsPage)>, Failure> {
    // The first drops of all kinds come with the settings.
    let is_asked = asked.kind().is_some() || asked.before.is_some();
    let older = async {
        if is_asked {
            read_history(visit, asked).await.ok()
        } else {
            None
        }
    };
    let (shell, zone, answer, older, channels, roles, catalogue, economy) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, headers),
        visit.timezone(engine),
        read_answer::<Answer>(drops::settings::read(visit.engine(), visit.member.clone())),
        older,
        text_channels(visit),
        roles(visit),
        catalogue(visit),
        read_answer::<Economy>(economy::game_settings::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = link_to(id, PATH);
    let is_rpg_on =
        economy.is_some_and(|answer| answer.config.enabled && answer.config.rpg_enabled);
    let is_module_on = state
        .modules
        .iter()
        .any(|module| module.id == MODULE && module.is_on());

    let settings = answer.map(|answer| {
        let known = Known {
            state: &state,
            channels: channels.as_deref(),
            catalogue: &catalogue,
            outcomes: &answer.weekly_outcomes,
        };
        let place = asked.place(&here);
        let history = match &older {
            Some(page) => History::of(&page.drops, page.has_more, &place, &zone),
            None if is_asked => History::of(&[], false, &place, &zone),
            None => History::of(
                &answer.recent_drops,
                answer.recent_drops_has_more,
                &place,
                &zone,
            ),
        };
        let kinds = KindForm::all(&answer.configs, &known);
        Settings {
            state: State {
                is_on: answer.global.drops_enabled,
                is_rpg_on,
                announcement: answer.announcement,
            },
            abandoned: (answer.abandoned_claims > 0).then(|| {
                text_with(
                    "drop_abandoned_claims_title",
                    &[("count", &answer.abandoned_claims.to_string())],
                )
            }),
            is_paused: is_module_on && !answer.global.drops_enabled,
            global: GlobalForm::of(&answer.global, channels, roles),
            version: Version {
                global: answer.global,
                kinds: answer.configs,
            },
            kinds,
            history,
        }
    });

    let global = Tab {
        id: SHARED_PART,
        label: text("drop_tab_global"),
        icon: "settings",
    };
    let kinds = SHOWN.iter().map(|&(id, label, _, icon)| Tab {
        id,
        label: text(label),
        icon,
    });
    let page = DropsPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage: state.may_configure(MODULE) || visit.member.access.can_manage_settings(),
        address: asked.address(id),
        here,
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("drop_page_title"))]),
        tabs: std::iter::once(global).chain(kinds).collect(),
        settings,
        text: kept_texts(TEXTS),
    };
    Ok(Some((shell, page)))
}
