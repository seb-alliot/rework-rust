//! `/dashboard/{guild_id}/drops`: what falls in the channels of the server, as
//! `Drops.svelte` shows it. One form holds the shared settings and those of
//! each kind; the script of the page asks for the older drops with
//! `?part=history` and for the winners of one with `?winners=…&part=1`.
mod global_form;
mod history;
mod kind_form;
mod rules;
mod saved;
mod steps;
mod texts;

use runique::prelude::serde_json::{Value as Json, json};
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use self::{
    global_form::GlobalForm,
    history::{History, WinnerChip},
    kind_form::{KindForm, Known, SHOWN},
    saved::{Answer, Catalogue, Economy, HistoryAnswer, WinnersAnswer},
};
use crate::common::response::Failure;
use crate::guild::drops;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{roles, text_channels},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/leveling/drops.html";
const HISTORY: &str = "pages/dashboard/leveling/drops_history.html";
const WINNERS: &str = "pages/dashboard/leveling/drops_winners.html";
const PATH: &str = "/drops";
const MODULE: &str = "drops";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The only kind the history shows.
    history: Option<String>,
    /// The drops that fell before that instant.
    before: Option<String>,
    /// The drop whose winners are asked for.
    winners: Option<String>,
    part: Option<String>,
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

/// What `pages/dashboard/leveling/drops.html` shows.
#[derive(Serialize)]
struct DropsPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    api: String,
    here: String,
    tabs: Vec<Tab>,
    /// `None` when the bot doesn't answer.
    settings: Option<Settings>,
    text: Texts,
}

/// What `pages/dashboard/leveling/drops_history.html` shows.
#[derive(Serialize)]
struct HistoryPart {
    history: Option<History>,
    text: Texts,
}

/// What `pages/dashboard/leveling/drops_winners.html` shows.
#[derive(Serialize)]
struct WinnersPart {
    /// They can't be read.
    has_failed: bool,
    winners: Vec<WinnerChip>,
    text: Texts,
}

pub async fn drops(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    if let (Some(drop_id), Some(_)) = (&asked.winners, &asked.part) {
        let (shell, answer) = tokio::join!(
            page_frame::load(&engine, &visit.member, PATH),
            read_answer::<WinnersAnswer>(async {
                drops::winners::read(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("drop_id", drop_id)?,
                )
                .await
            }),
        );
        if shell?.is_none() {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        let part = WinnersPart {
            has_failed: answer.is_none(),
            winners: answer
                .map(|answer| answer.winners.into_iter().map(WinnerChip::of).collect())
                .unwrap_or_default(),
            text: texts(texts::TEXTS),
        };
        return Ok(visit.show_part(WINNERS, "part", &part).await);
    }

    let shown_kind = asked
        .history
        .as_deref()
        .and_then(|asked| SHOWN.iter().find(|(key, ..)| *key == asked))
        .map(|&(key, ..)| key);
    // The first drops of all kinds come with the settings.
    let history_path = (shown_kind.is_some() || asked.before.is_some()).then(|| {
        let mut query = Vec::new();
        if let Some(kind) = shown_kind {
            query.push(format!("type={kind}"));
        }
        if let Some(before) = &asked.before {
            query.push(format!("before={}", urlencoding::encode(before)));
        }
        format!("{PATH}/history?{}", query.join("&"))
    });
    let older = async {
        match &history_path {
            Some(path) => {
                read_answer::<HistoryAnswer>(async {
                    let asked = query_in(path)?;
                    drops::history::read(visit.engine(), visit.member.clone(), asked).await
                })
                .await
            }
            None => None,
        }
    };
    let here = link_to(visit.guild_id(), PATH);

    if asked.part.is_some() && history_path.is_some() {
        let (shell, zone, older) = tokio::join!(
            page_frame::load(&engine, &visit.member, PATH),
            visit.timezone(&engine),
            older,
        );
        if shell?.is_none() {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        let zone = zone?;
        let part = HistoryPart {
            history: older
                .map(|page| History::of(&page.drops, page.has_more, shown_kind, &here, &zone)),
            text: texts(texts::TEXTS),
        };
        return Ok(visit.show_part(HISTORY, "part", &part).await);
    }

    let (shell, zone, answer, older, channels, roles, catalogue, economy) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        read_answer::<Answer>(drops::settings::read(visit.engine(), visit.member.clone())),
        older,
        text_channels(&visit),
        roles(&visit),
        read_answer::<Catalogue>(economy::items::read(visit.engine(), visit.member.clone())),
        read_answer::<Economy>(economy::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let catalogue = catalogue.map(|answer| answer.items).unwrap_or_default();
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
        let history = match (&history_path, &older) {
            (None, _) => History::of(
                &answer.recent_drops,
                answer.recent_drops_has_more,
                None,
                &here,
                &zone,
            ),
            (Some(_), Some(page)) => {
                History::of(&page.drops, page.has_more, shown_kind, &here, &zone)
            }
            (Some(_), None) => History::of(&[], false, shown_kind, &here, &zone),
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
        id: "global",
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
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        here,
        tabs: std::iter::once(global).chain(kinds).collect(),
        settings,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "drops", &page).await)
}
