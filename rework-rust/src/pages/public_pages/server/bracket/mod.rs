//! `/{guild_id}/brackets/{tournament_id}`: a tournament of the Tournaments module
//! as its message on Discord and its staff link to it: the board of each phase,
//! the ranking, who won and who plays.
mod bot_answers;
mod followed;

use runique::{
    axum::extract::Request,
    prelude::{serde_json::json, *},
};

use super::{FRAME_TEXTS, Notice, Server, ZONE, open_public_page, rendered};
use crate::is_plain;
use base_bot::relay::Refusal;
use base_web::request::VisitorIp;
use bot_answers::{Answer, Entrant, Tournament};
use followed::Followed;
use guild_tournaments::public_page;
use page_tournaments::{
    answer::{Board, Draw, Status},
    labels::{phase_name, phase_summary, status_of, text_of},
    phase_board::{Painter, initial_of},
    sheet::{BoardTab, Standings, next_reading, standings},
    studio::FORMAT_TEXTS,
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_of, read_answer_or_why},
    },
    writing::{
        kept_texts::kept_lists,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/public_server/bracket.html";

/// In seconds, while something can still change.
const READ_AGAIN_EVERY: f64 = 30.0;

const TEXTS: &[&str] = &[
    "e6_searchable_select_no_results",
    "trn_col_place",
    "trn_draw_title",
    "trn_follow_label",
    "trn_follow_none",
    "trn_public_no_entrant",
    "trn_public_not_started",
    "trn_public_subtitle",
    "trn_standings_running",
    "trn_tab_board",
    "trn_tab_entrants",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    tournament_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    phase: Option<usize>,
}

/// What `pages/public_server/bracket.html` shows.
#[derive(Serialize)]
struct BracketPage {
    server: Server,
    title: String,
    description: String,
    notice: Option<Notice>,
    is_live: bool,
    shown: Option<Shown>,
    /// In seconds; `None` once nothing changes any more.
    refresh: Option<f64>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    title: String,
    description: String,
    status: String,
    tone: &'static str,
    /// Its phases, its teams.
    lines: Vec<String>,
    champion: Option<Champion>,
    is_open: bool,
    /// Once it has started.
    board: Option<BoardTab>,
    /// Not during a draw.
    follow: Option<Followed>,
    standings: Option<Standings>,
    entrants: Vec<EntrantRow>,
}

#[derive(Serialize)]
struct Champion {
    name: String,
    avatar_url: String,
}

#[derive(Serialize)]
struct EntrantRow {
    seed: String,
    label: String,
    is_empty: bool,
    avatar_url: String,
    initial: String,
    withdrawn: bool,
    members: String,
}

impl EntrantRow {
    fn of(entrant: &Entrant) -> Self {
        Self {
            seed: match entrant.seed {
                0 => String::new(),
                seed => seed.to_string(),
            },
            label: entrant.name.clone(),
            is_empty: false,
            avatar_url: entrant.avatar_url.clone().unwrap_or_default(),
            initial: initial_of(&entrant.name),
            withdrawn: entrant.withdrawn,
            members: entrant.members.join(", "),
        }
    }
}

pub async fn bracket(
    Path(InPath {
        guild_id,
        tournament_id,
    }): Path<InPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Request,
) -> Response {
    if !is_plain(&tournament_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match open_public_page(&engine, &guild_id, None, request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let named = json!({ "guild_id": guild_id, "tournament_id": tournament_id });
    let answer = read_answer_or_why::<Answer>(async move {
        let path = path_of(named)?;
        public_page::read(Extension(engine), visitor, path).await
    })
    .await;
    let page = BracketPage::of(guild_id, answer, asked.phase);
    rendered(request, TEMPLATE, "bracket", &page).await
}

fn told(icon: &'static str, title: &str, about: &str) -> Notice {
    Notice::new(icon, text(title), text(about))
}

fn not_found_notice() -> Notice {
    told(
        "search",
        "trn_public_not_found_title",
        "trn_public_not_found_desc",
    )
}

impl BracketPage {
    fn of(guild_id: String, answer: Result<Answer, Refusal>, phase: Option<usize>) -> Self {
        let answer = match answer {
            Ok(answer) => answer,
            Err(refusal) => {
                let notice = if refusal.status == StatusCode::NOT_FOUND {
                    not_found_notice()
                } else {
                    let why = refusal_texts::refusal_text(refusal);
                    Notice::failure(text("trn_public_error_title"), why)
                };
                return Self::saying(Server::of(guild_id, None, None), notice);
            }
        };
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        if !answer.enabled {
            let notice = told(
                "trophy",
                "trn_public_disabled_title",
                "trn_public_disabled_desc",
            );
            return Self::saying(server, notice);
        }
        let (Some(tournament), Some(board)) = (answer.tournament, answer.board) else {
            return Self::saying(server, not_found_notice());
        };
        let status = tournament.status;
        let is_live = status == Status::Running;
        let every = answer
            .draw
            .as_ref()
            .map_or(READ_AGAIN_EVERY, |draw| next_reading(draw) as f64 / 1000.0);
        let named = [
            ("title", tournament.title.as_str()),
            ("guildName", server.said()),
        ];
        Self {
            title: text_with("trn_public_title", &named),
            refresh: (is_live || status == Status::Registration).then_some(every),
            is_live,
            shown: Some(Shown::of(
                tournament,
                &answer.entrants,
                &board,
                answer.draw.as_ref(),
                phase,
            )),
            ..Self::empty(server, None)
        }
    }

    fn saying(server: Server, notice: Notice) -> Self {
        Self::empty(server, Some(notice))
    }

    fn empty(server: Server, notice: Option<Notice>) -> Self {
        Self {
            title: text("trn_public_subtitle"),
            description: text_with("trn_public_meta_desc", &[("guildName", server.said())]),
            server,
            notice,
            is_live: false,
            shown: None,
            refresh: None,
            text: kept_lists(&[TEXTS, FRAME_TEXTS, FORMAT_TEXTS]),
        }
    }
}

impl Shown {
    fn of(
        tournament: Tournament,
        entrants: &[Entrant],
        board: &Board,
        draw: Option<&Draw>,
        phase: Option<usize>,
    ) -> Self {
        let avatars = entrants
            .iter()
            .filter_map(|entrant| Some((entrant.id.as_str(), entrant.avatar_url.as_deref()?)))
            .collect();
        let painter = Painter::to_show(avatars, ZONE);
        // Without a choice, the phase being played.
        let playing = || board.phases.iter().position(|phase| !phase.complete);
        let phase = phase
            .filter(|phase| *phase < board.phases.len())
            .or_else(playing)
            .unwrap_or(0);
        let phases: Vec<_> = tournament
            .phases
            .iter()
            .enumerate()
            .map(|(index, phase)| {
                let name = phase_name(&phase.name, index);
                format!("{name}: {}", phase_summary(phase))
            })
            .collect();
        let mut lines = vec![phases.join(" → ")];
        if tournament.team_size > 1 {
            lines.push(text_of("trn_teams_line", &[("size", tournament.team_size)]));
        }
        let has_started = tournament.started_at.is_some();
        let is_played = has_started && draw.is_none();
        let hint = (is_played && tournament.status == Status::Running)
            .then(|| text("trn_public_refresh_hint"));
        let (status, tone) = status_of(tournament.status);
        Self {
            status,
            tone,
            lines,
            champion: board.champion.as_ref().map(|champion| Champion {
                name: text_with("trn_champion", &[("name", &champion.name)]),
                avatar_url: painter.avatar(&champion.id),
            }),
            is_open: tournament.status == Status::Registration,
            board: has_started.then(|| BoardTab::to_follow(board, draw, phase, &painter, hint)),
            follow: is_played.then(|| Followed::of(entrants, board)),
            standings: is_played.then(|| standings(board, &painter)),
            entrants: entrants.iter().map(EntrantRow::of).collect(),
            id: tournament.id,
            title: tournament.title,
            description: tournament.description,
        }
    }
}
