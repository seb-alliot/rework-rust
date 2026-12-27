//! `GET /api/public/guilds/{guild_id}/tournaments/{event_id}`: the board of a
//! published tournament, as its public page shows it to anyone.
use runique::{prelude::*, translation::t};

use super::computed_board::{ShownBoard, event_board};
use crate::{ShownServer, public_quiz::runs, shown_server};
use base_web::{
    limits::rate_limiter,
    request::VisitorIp,
    response::{Failure, json_error},
};
use base_writing::format::{is_discord_id, is_public_id};
use entities_community_life::event::{self, EventType};
use guild_core::network::data_server;

/// A visitor reads a board 60 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=5")];
const DRAFT: &str = "DRAFT";

#[derive(Deserialize)]
pub struct TournamentInPath {
    guild_id: String,
    event_id: String,
}

#[derive(Serialize)]
struct PublicBoard {
    #[serde(flatten)]
    server: ShownServer,
    #[serde(flatten)]
    tournament: ShownBoard,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(TournamentInPath { guild_id, event_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) || !is_public_id(&event_id) {
        let why = t("api.tournament_address_invalid");
        return Ok(json_error(StatusCode::BAD_REQUEST, &why));
    }
    if !READS.is_allowed(&visitor.key()) {
        let why = t("api.too_many_requests_later");
        return Ok(json_error(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    let db = &engine.db;

    // The server's filter keeps a tournament from being read from another
    // server's address; a draft stays private until the staff publishes it.
    let data_id = data_server(db, &guild_id).await;
    let event = event::Entity::find_by_id(event_id)
        .filter(event::Column::GuildId.eq(data_id))
        .filter(event::Column::Kind.eq(EventType::Tournament))
        .one(db)
        .await?
        .filter(|event| event.status.db_value() != DRAFT);
    let shown = match event {
        Some(event) if runs(db, &guild_id).await? => event,
        _ => {
            let why = t("api.public_tournament_not_found");
            return Ok(json_error(StatusCode::NOT_FOUND, &why));
        }
    };

    let (server, tournament) = tokio::join!(shown_server(&guild_id), event_board(&engine, shown),);
    Ok((
        KEPT,
        Json(PublicBoard {
            server,
            tournament: tournament?,
        }),
    )
        .into_response())
}
