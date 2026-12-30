//! `GET /api/public/guilds/{guild_id}/brackets/{tournament_id}`: a tournament as
//! its public page shows it to anyone: its phases, its board and the names and
//! pictures of its entrants. Never the Discord identifier of a player, nor the
//! channel, the roles asked for or the author of the tournament.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{
    TOURNAMENTS,
    board::{
        Board,
        draw::Draw,
        phases::{self, Phase},
    },
    whole::{Whole, picture, whole},
};
use base_redis::shared_with_bot;
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::format::{is_discord_id, is_public_id, iso_date};
use entities_community_life::tournament::{Entity, Model};
use guild_core::{
    network::data_server,
    public_page::{ShownServer, admit, runs, shown_server},
};

/// A visitor reads a board 60 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

/// The page reads the board again every 30 seconds: a result shows soon.
const SECONDS_KEPT: u64 = 10;
/// A name comes out every few seconds during a live draw.
const SECONDS_KEPT_IN_DRAW: u64 = 1;

/// Those anyone may see; a draft stays the staff's.
const PUBLIC: [&str; 4] = ["REGISTRATION", "RUNNING", "FINISHED", "CANCELLED"];

#[derive(Deserialize)]
pub struct BracketInPath {
    guild_id: String,
    tournament_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicTournament<'a> {
    id: &'a str,
    title: &'a str,
    description: &'a str,
    status: &'a str,
    /// Without the matches picked by hand: the board already follows them.
    phases: Vec<Phase>,
    team_size: i32,
    started_at: Option<String>,
    finished_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicEntrant<'a> {
    id: &'a str,
    name: &'a str,
    /// 0 for a name not drawn yet.
    seed: i64,
    avatar_url: Option<String>,
    withdrawn: bool,
    /// The names of the players of a team, the captain first.
    members: Vec<&'a str>,
}

#[derive(Serialize)]
struct BracketAnswer<'a> {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
    tournament: PublicTournament<'a>,
    entrants: Vec<PublicEntrant<'a>>,
    board: &'a Board,
    draw: Option<&'a Draw>,
}

#[derive(Serialize)]
struct ClosedAnswer {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
}

fn public(tournament: &Model) -> PublicTournament<'_> {
    let phases = phases::read(&tournament.phases).into_iter();
    PublicTournament {
        id: &tournament.id,
        title: &tournament.title,
        description: &tournament.description,
        status: &tournament.status,
        phases: phases
            .map(|phase| Phase {
                layout: None,
                ..phase
            })
            .collect(),
        team_size: tournament.team_size,
        started_at: tournament.started_at.as_ref().map(iso_date),
        finished_at: tournament.finished_at.as_ref().map(iso_date),
    }
}

fn entrants(whole: &Whole) -> Vec<PublicEntrant<'_>> {
    let seeds = whole.loaded.board.seeds();
    let entrants = whole.loaded.entrants.iter();
    entrants
        .map(|entrant| {
            let id = entrant.id.as_str();
            let user_id = entrant.user_id.as_deref();
            let team = whole.teams.get(id);
            let players = team.map_or(&[][..], |team| team.players.as_slice());
            PublicEntrant {
                id,
                name: &entrant.name,
                seed: seeds.get(id).copied().unwrap_or(0),
                avatar_url: user_id.and_then(|user_id| picture(user_id, &whole.known)),
                withdrawn: entrant.withdrawn_at.is_some(),
                members: players.iter().map(|player| player.name.as_str()).collect(),
            }
        })
        .collect()
}

fn seconds_kept(is_in_draw: bool) -> u64 {
    if is_in_draw {
        SECONDS_KEPT_IN_DRAW
    } else {
        SECONDS_KEPT
    }
}

fn answered(payload: impl Serialize, is_in_draw: bool) -> Response {
    let kept = format!("public, max-age={}", seconds_kept(is_in_draw));
    ([("cache-control", kept)], Json(payload)).into_response()
}

/// `GET /api/public/guilds/{guild_id}/brackets/{tournament_id}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(BracketInPath {
        guild_id,
        tournament_id,
    }): Path<BracketInPath>,
) -> Result<Response, Failure> {
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    if !is_discord_id(&guild_id) || !is_public_id(&tournament_id) {
        let why = "api.tournament_address_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    admit(&READS, &visitor, "api.too_many_requests_later")?;
    let key = format!("guild:{guild_id}:public-bracket:{tournament_id}");
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        let is_in_draw = kept.get("draw").is_some_and(|draw| !Value::is_null(draw));
        return Ok(answered(kept, is_in_draw));
    }
    let db = &engine.db;

    let (server, runs) = tokio::join!(shown_server(&guild_id), runs(db, &guild_id, TOURNAMENTS));
    if !runs? {
        let closed = ClosedAnswer {
            enabled: false,
            server,
        };
        return Ok(Json(closed).into_response());
    }
    // The server's filter keeps a tournament from being read from another
    // server's address.
    let data_id = data_server(db, &guild_id).await;
    let tournament = search!(Entity => Id eq tournament_id.as_str(), GuildId eq data_id)
        .first(db)
        .await?
        .filter(|tournament| PUBLIC.contains(&tournament.status.as_str()))
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.public_tournament_not_found"))?;
    let whole = whole(db, &guild_id, &tournament).await?;
    let draw = whole.loaded.draw.as_ref();
    let payload = BracketAnswer {
        enabled: true,
        server,
        tournament: public(&tournament),
        entrants: entrants(&whole),
        board: &whole.loaded.board,
        draw,
    };
    let seconds = seconds_kept(draw.is_some());
    shared_with_bot::keep(&engine, &key, &payload, seconds).await;
    Ok(answered(&payload, draw.is_some()))
}
