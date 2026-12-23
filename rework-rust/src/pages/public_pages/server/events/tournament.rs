//! `/{guild_id}/tournaments/{event_id}`: the tree and the ranking of a tournament
//! of the Events module, as its announcement on Discord links to it.
use runique::{axum::extract::Request, prelude::serde_json::json, prelude::*};

use super::{Header, Notice, notice_of, state_of};
use crate::{
    bot::relay::Refusal,
    common::request::VisitorIp,
    guild::events::tournament::public_page,
    pages::{
        dashboard::{
            moderation::event_control::{
                answer::Tournament, tournament_board::Board, tournament_panel::Standings,
            },
            shared::{
                measures::PageTab,
                route_answers::{path_of, read_answer_or_why},
                translated_texts::{Texts, text, text_with, texts},
            },
        },
        public_pages::{
            is_plain,
            server::{opened, rendered},
        },
    },
};

const TEMPLATE: &str = "pages/public_server/event_tournament.html";
const STANDINGS: &str = "standings";

const TEXTS: &[&str] = &[
    "common_retry",
    "ev_status_completed",
    "tn_champion",
    "tn_col_losses",
    "tn_col_place",
    "tn_col_sets",
    "tn_col_wins",
    "tn_export_failed",
    "tn_export_png",
    "tn_live",
    "tn_powered_by",
    "tn_public_not_started_title",
    "tn_public_refresh_hint",
    "tn_registrations_open",
    "tn_still_in",
    "tn_tabs_label",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    event_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    tab: String,
}

/// What `guild::events::tournament::public_page` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    guild_name: String,
    guild_icon: Option<String>,
    #[serde(flatten)]
    tournament: Tournament,
}

/// What `pages/public_server/event_tournament.html` shows.
#[derive(Serialize)]
struct TournamentPage {
    server_id: String,
    title: String,
    description: String,
    notice: Option<Notice>,
    shown: Option<Shown>,
    text: Texts,
}

#[derive(Serialize)]
struct Shown {
    header: Header,
    about: Option<String>,
    champion: Option<String>,
    /// Before the tree is drawn.
    waits: Option<String>,
    tabs: Vec<PageTab>,
    board: Option<Board>,
    standings: Option<Standings>,
}

pub async fn tournament(
    Path(InPath { guild_id, event_id }): Path<InPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Request,
) -> Response {
    if !is_plain(&event_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match opened(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let named = json!({ "guild_id": guild_id, "event_id": event_id });
    let answer = read_answer_or_why::<Answer>(async move {
        let path = path_of(named)?;
        public_page::read(Extension(engine), visitor, path).await
    })
    .await;
    let page = TournamentPage::of(guild_id, answer, asked.tab == STANDINGS);
    rendered(request, TEMPLATE, "tournament", &page).await
}

impl TournamentPage {
    fn of(server_id: String, answer: Result<Answer, Refusal>, wants_standings: bool) -> Self {
        let text_of_page = texts(TEXTS);
        let answer = match answer {
            Ok(answer) => answer,
            Err(refusal) => {
                let lost = ("tn_public_missing_title", "tn_public_missing_desc");
                let failed = ("tn_public_error_title", "tn_public_error_desc");
                return Self {
                    server_id,
                    title: text("tn_public_fallback_title"),
                    description: String::new(),
                    notice: Some(notice_of(&refusal, "trophy", lost, failed)),
                    shown: None,
                    text: text_of_page,
                };
            }
        };
        let named = [
            ("title", answer.tournament.event.title.as_str()),
            ("guild", answer.guild_name.as_str()),
        ];
        Self {
            server_id,
            title: text_with("tn_public_page_title", &named),
            description: text_with("tn_public_meta_desc", &named),
            notice: None,
            shown: Some(Shown::of(answer, wants_standings)),
            text: text_of_page,
        }
    }
}

impl Shown {
    fn of(answer: Answer, wants_standings: bool) -> Self {
        let Answer {
            guild_name,
            guild_icon,
            tournament,
        } = answer;
        let is_seeded = tournament.seeded;
        let tab = |name: &str, icon, id: &str, active| PageTab {
            label: text(name),
            icon,
            href: format!("?tab={id}"),
            active,
        };
        Self {
            waits: (!is_seeded).then(|| {
                text_with(
                    "tn_public_not_started_desc",
                    &[("count", &tournament.registrations.to_string())],
                )
            }),
            tabs: vec![
                tab("tn_tab_board", "git-branch", "board", !wants_standings),
                tab("tn_tab_standings", "trophy", STANDINGS, wants_standings),
            ],
            board: (is_seeded && !wants_standings).then(|| Board::to_follow(&tournament)),
            standings: (is_seeded && wants_standings).then(|| Standings::of(&tournament)),
            champion: tournament.champion.map(|champion| champion.name),
            about: tournament
                .event
                .description
                .filter(|about| !about.is_empty()),
            header: Header {
                server: guild_name,
                server_icon: guild_icon,
                state: state_of(&tournament.event.status),
                title: tournament.event.title,
            },
        }
    }
}
