//! `/dashboard/{guild_id}/drops`: what falls in the channels of the server, as
//! `Drops.svelte` shows it. One form holds the shared settings and those of
//! each kind. The address holds the only kind the history shows (`?history=XP`)
//! and the date the drops shown are older than (`?before=`); htmx also asks for the
//! winners of one (`?winners=`).
mod global_form;
mod history;
mod kind_form;
mod rules;
mod saved;
mod steps;
mod texts;
mod writes;

use runique::prelude::serde_json::{Value as Json, json};
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    global_form::GlobalForm,
    history::{History, Place, WinnerChip},
    kind_form::{KindForm, Known, SHOWN},
    saved::{Answer, Catalogue, Economy, GameItem, HistoryAnswer, WinnersAnswer},
};
use crate::bot::relay::Refusal;
use crate::common::response::Failure;
use crate::formulaires::drops::SHARED_PART;
use crate::guild::drops;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::{
    path_with, query_in, read_answer, read_answer_or_why,
};
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices::{roles, text_channels},
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        translated_texts::{Texts, text, text_with, texts},
    },
};
pub use writes::{new_item, resume, save};

const TEMPLATE: &str = "pages/dashboard/leveling/drops.html";
/// What the form changes, for htmx.
const PART: &str = "pages/dashboard/leveling/_drops_content.html";
const HISTORY: &str = "pages/dashboard/leveling/_drops_history.html";
/// The rows to add to it.
const OLDER: &str = "pages/dashboard/leveling/_drops_older.html";
const WINNERS: &str = "pages/dashboard/leveling/_drops_winners.html";
const PATH: &str = "/drops";
const MODULE: &str = "drops";

/// The parts of the page the history is asked for: `components/drops/history.html`.
const HISTORY_ID: &str = "drops-history";
const OLDER_ID: &str = "drops-history-more";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The only kind the history shows.
    history: Option<String>,
    /// The drops that fell before that instant.
    before: Option<String>,
    /// The drop whose winners are asked for.
    winners: Option<String>,
}

impl Asked {
    /// `None` too for a kind the page doesn't know.
    fn kind(&self) -> Option<&'static str> {
        let asked = self.history.as_deref()?;
        let shown = SHOWN.iter().find(|(key, ..)| *key == asked);
        shown.map(|&(key, ..)| key)
    }

    /// The page, with its history as it is now.
    fn address(&self, guild_id: &str) -> String {
        let here = link_to(guild_id, PATH);
        match self.kind() {
            Some(kind) => format!("{here}?history={kind}"),
            None => here,
        }
    }

    fn place<'a>(&self, here: &'a str) -> Place<'a> {
        Place {
            here,
            kind: self.kind(),
            is_older: self.before.is_some(),
        }
    }
}

/// As `components/actions/tabs.html` takes it.
#[derive(Serialize)]
struct Tab {
    id: &'static str,
    label: String,
    icon: &'static str,
}

/// The settings, when the bot gives them.
#[derive(Serialize)]
struct Settings {
    /// What the bot holds: the page opens again when it changes.
    version: Json,
    /// What the script reads beside the fields.
    state: Json,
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
struct DropsPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    here: String,
    /// The same with the kind the history shows.
    address: String,
    /// The question asked before edits are lost.
    unsaved: String,
    tabs: Vec<Tab>,
    /// `None` when the bot doesn't answer.
    settings: Option<Settings>,
    text: Texts,
}

/// What `pages/dashboard/leveling/_drops_history.html` and `_drops_older.html` show.
#[derive(Serialize)]
struct HistoryPart {
    history: History,
    text: Texts,
}

/// What `pages/dashboard/leveling/_drops_winners.html` shows.
#[derive(Serialize)]
struct WinnersPart {
    drop_id: String,
    /// They can't be read.
    has_failed: bool,
    winners: Vec<WinnerChip>,
    text: Texts,
}

pub async fn drops(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    if !is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, &asked).await;
    }
    if let Some(drop_id) = &asked.winners {
        return show_winners(&engine, &visit, request, drop_id).await;
    }
    let target = request.headers.get("hx-target");
    let is_for = |id: &str| target.is_some_and(|target| target.as_bytes() == id.as_bytes());
    let template = if is_for(HISTORY_ID) {
        HISTORY
    } else if is_for(OLDER_ID) {
        OLDER
    } else {
        return show(&engine, &visit, request, &asked).await;
    };
    show_history(&engine, &visit, request, &asked, template).await
}

/// The drops `asked` for.
async fn read_history(visit: &Visit, asked: &Asked) -> Result<HistoryAnswer, Refusal> {
    let mut query = Vec::new();
    if let Some(kind) = asked.kind() {
        query.push(format!("type={kind}"));
    }
    if let Some(before) = &asked.before {
        query.push(format!("before={}", urlencoding::encode(before)));
    }
    let path = format!("{PATH}/history?{}", query.join("&"));
    read_answer_or_why::<HistoryAnswer>(async {
        drops::history::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await
}

async fn show_history(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    template: &str,
) -> Result<Response, Failure> {
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_history(visit, asked),
    );
    if shell?.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let zone = zone?;
    // What is shown stays, and the page says why it went wrong.
    let answer = match answer {
        Ok(answer) => answer,
        Err(refusal) => {
            let status = refusal.status;
            let why = match status {
                StatusCode::GATEWAY_TIMEOUT => refusal_texts::too_long(),
                _ => refusal_texts::why(refusal),
            };
            return Err(Failure::refused(status, &why));
        }
    };
    let here = link_to(visit.guild_id(), PATH);
    let part = HistoryPart {
        history: History::of(&answer.drops, answer.has_more, &asked.place(&here), &zone),
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, template, None, "part", &part))
}

async fn show_winners(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    drop_id: &str,
) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<WinnersAnswer>(async {
            let drop_id = path_with("drop_id", drop_id)?;
            drops::winners::read(visit.engine(), visit.member.clone(), drop_id).await
        }),
    );
    if shell?.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let part = WinnersPart {
        drop_id: drop_id.to_owned(),
        has_failed: answer.is_none(),
        winners: answer
            .map(|answer| answer.winners.into_iter().map(WinnerChip::of).collect())
            .unwrap_or_default(),
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, WINNERS, None, "part", &part))
}

/// The items of the game; none when they can't be read.
async fn catalogue(visit: &Visit) -> Vec<GameItem> {
    let answer = economy::items::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Catalogue>(answer).await;
    answer.map(|answer| answer.items).unwrap_or_default()
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(engine, visit, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "drops", &page))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, DropsPage)>, Failure> {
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
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Answer>(drops::settings::read(visit.engine(), visit.member.clone())),
        older,
        text_channels(visit),
        roles(visit),
        catalogue(visit),
        read_answer::<Economy>(economy::settings::read(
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
            version: json!({"global": &answer.global, "kinds": &answer.configs}),
            state: json!({
                "isOn": answer.global.drops_enabled,
                "isRpgOn": is_rpg_on,
                "announcement": &answer.announcement,
            }),
            abandoned: (answer.abandoned_claims > 0).then(|| {
                text_with(
                    "drop_abandoned_claims_title",
                    &[("count", &answer.abandoned_claims.to_string())],
                )
            }),
            is_paused: is_module_on && !answer.global.drops_enabled,
            global: GlobalForm::of(&answer.global, channels.clone(), roles),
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
        modules: link_to(id, "/modules"),
        may_manage: state.may_configure(MODULE) || visit.member.access.can_manage_settings(),
        address: asked.address(id),
        here,
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("drop_page_title"))]),
        tabs: std::iter::once(global).chain(kinds).collect(),
        settings,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}
