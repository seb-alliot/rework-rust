//! `/dashboard/{guild_id}/tournaments`: the staff picks a format, enters the
//! players and says who wins; `guild_tournaments` works out the board. The address holds the
//! tournament (`?t={id}`) with its tab, its phase (`&phase=1`), the match whose
//! result is entered (`&match=0-W-1-0`) or the matches picked by hand
//! (`&layout=1`), and the studio (`?new=1`, `?edit={id}`).
pub mod answer;
mod entrants;
mod hand_layout;
pub mod labels;
mod list;
mod match_form;
mod page_texts;
pub mod phase_board;
mod results;
mod routes;
pub mod sheet;
pub mod studio;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use answer::{Answer, Detail, Status};
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_tournaments::{listing, sheet as guild_sheet};
use list::List;
use page_texts::TEXTS;
use sheet::{Known, Sheet};
use studio::{FORMAT_TEXTS, Start, Studio};
use tools::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

pub use routes::routes;
pub use studio::studio_format;
pub use writes::{
    add, add_entrant, add_player, admit, change, change_entrant, copy, enter_result, lay_out,
    order_entrants, paste_entrants, remove_player, reset_layout, save, schedule, settle_entrant,
    start, undo,
};

const TEMPLATE: &str = "pages/dashboard/community/tournaments.html";

/// What its links and its forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_tournaments_content.html";

const PATH: &str = "/tournaments";
const EVENTS: &str = "/events";

const MODULE: &str = "tournaments";

const LONGEST_ID: usize = 64;

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Tab {
    #[default]
    Board,
    /// While it runs.
    Play,
    Entrants,
    Standings,
    /// For who enters the results.
    History,
}

impl Tab {
    /// As the address names it.
    fn id(self) -> &'static str {
        match self {
            Self::Board => "board",
            Self::Play => "play",
            Self::Entrants => "entrants",
            Self::Standings => "standings",
            Self::History => "history",
        }
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The tournament opened.
    t: Option<String>,
    #[serde(default)]
    tab: Tab,
    #[serde(default)]
    phase: usize,
    /// `phase-stage-round-position`.
    #[serde(rename = "match")]
    played: Option<String>,
    layout: Option<String>,
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/community/tournaments.html` shows.
#[derive(Serialize)]
struct TournamentsPage {
    is_off: bool,
    module: PageModule,
    address: String,
    /// The page of the other tab.
    events: String,
    may_manage: bool,
    content: Content,
    text: Texts,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Content {
    List(List),
    Sheet(Box<Sheet>),
    Studio(Box<Studio>),
}

/// Whether it may be the id of a tournament.
fn is_id(id: &str) -> bool {
    (1..=LONGEST_ID).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// A tournament, with its entrants and its board.
async fn detail_of(visit: &Visit, id: &str) -> Option<Detail> {
    read_answer(async {
        let id = path_with("tournament_id", id)?;
        let sheet = guild_sheet::read(visit.engine(), visit.member.clone(), id);
        Ok::<_, Failure>(sheet.await)
    })
    .await
}

pub async fn tournaments(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// The page as `asked`, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    // The API refuses the others, whatever they may do with the module.
    let may_manage = visit.member.access.can_manage_settings();
    let edited = asked.edit.as_deref().filter(|_| may_manage);
    let opened = edited.or(asked.t.as_deref()).filter(|id| is_id(id));
    let detail = async { detail_of(visit, opened?).await };
    // Only the studio offers them.
    let roles = async {
        if edited.is_none() && !(may_manage && asked.new.is_some()) {
            return Vec::new();
        }
        server_choices::roles(visit).await.unwrap_or_default()
    };
    let (shell, answer, detail, channels, zone, roles) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(listing::read(visit.engine(), visit.member.clone())),
        detail,
        server_choices::writable_channels(visit),
        visit.timezone(engine),
        roles,
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let address = link_to(visit.guild_id(), PATH);
    let channels = channels.unwrap_or_default();
    let is_edited =
        |detail: &Detail| edited.is_some() && detail.tournament.status != Status::Cancelled;
    let edited_detail = detail.as_ref().filter(|detail| is_edited(detail));
    let is_new = may_manage && edited.is_none() && asked.new.is_some();
    let content = if is_new || edited_detail.is_some() {
        Content::Studio(Box::new(Studio::of(Start {
            saved: edited_detail,
            channels,
            roles,
            address: &address,
            zone,
        })))
    } else if let Some(detail) = &detail {
        let known = Known {
            detail,
            interested: answer.as_ref().and_then(|answer| {
                let listed = answer
                    .tournaments
                    .iter()
                    .find(|listed| listed.tournament.id == detail.tournament.id);
                listed?.interested
            }),
            channels: &channels,
            may_manage,
            address: &address,
            guild_id: visit.guild_id(),
            zone,
        };
        Content::Sheet(Box::new(known.sheet(&asked, visit).await))
    } else {
        Content::List(List::of(answer, &address, &zone))
    };
    let mut text = texts(TEXTS);
    text.extend(texts(FORMAT_TEXTS));
    let page = TournamentsPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        address,
        events: link_to(visit.guild_id(), EVENTS),
        may_manage,
        content,
        text,
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "tournaments",
        &page,
    ))
}

/// The same tournament, for whoever has the link.
fn public_address(guild_id: &str, id: &str) -> String {
    format!("{}/{guild_id}/brackets/{id}", SETTINGS.dashboard_url)
}
