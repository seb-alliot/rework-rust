//! `GET /api/public/guilds/{guild_id}/tournaments/{event_id}`: the board of a
//! published tournament, as its public page shows it to anyone.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::shown;
use crate::{
    common::{
        format::{is_discord_id, merged},
        limits::rate_limiter,
        request::VisitorIp,
        response::{Failure, json_error},
    },
    discord::identities,
    entities::{
        event::{self, EventType},
        guild,
    },
    guild::{events::EVENTS, features, network::data_server},
};

/// A visitor reads a board 60 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=5")];
const ICON_SIZE: u16 = 128;
const USUAL_SERVER_NAME: &str = "Kotbo Server";
const DRAFT: &str = "DRAFT";

#[derive(Deserialize)]
pub struct TournamentInPath {
    guild_id: String,
    event_id: String,
}

/// Letters, digits, `_` and `-`, 64 at most.
fn is_event_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'-')
}

/// Whether the events run on the server.
async fn runs(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let Some(known) = guild::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?
    else {
        return Ok(false);
    };
    let (_, running) = features::of_server(db, &known).await?;
    Ok(running.get(EVENTS) == Some(&true))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(TournamentInPath { guild_id, event_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) || !is_event_id(&event_id) {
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
    let owned = event::Entity::find_by_id(event_id.as_str())
        .filter(event::Column::GuildId.eq(data_id))
        .filter(event::Column::Kind.eq(EventType::Tournament))
        .one(db)
        .await?
        .is_some_and(|event| event.status.db_value() != DRAFT);
    if !owned || !runs(db, &guild_id).await? {
        let why = t("api.public_tournament_not_found");
        return Ok(json_error(StatusCode::NOT_FOUND, &why));
    }

    let (name, icon) = match identities::of_server(&guild_id, ICON_SIZE).await {
        Some((name, icon)) if !name.is_empty() => (name, icon),
        Some((_, icon)) => (USUAL_SERVER_NAME.to_string(), icon),
        None => (USUAL_SERVER_NAME.to_string(), None),
    };
    let tournament = shown(&engine, &event_id).await?;
    let server = json!({ "guildName": name, "guildIcon": icon });
    Ok((KEPT, Json(merged([server, tournament]))).into_response())
}
