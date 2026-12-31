//! `GET /api/public/guilds/{guild_id}/clans[/search?q=]`: the ranking of the
//! clans of a server, their latest scores, bets and debts, as their public page
//! shows them to anyone.
mod answers;
pub(crate) mod bets;
mod board;
mod debts;
mod people;
mod scores;
mod search;

use runique::prelude::*;

use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, VisitorIp},
    response::{Failure, json_text},
};
use guild_core::public_page::{admit, known_id};

pub use board::board;
pub use search::find;

/// A visitor reads the page 60 times a minute at most, and searches it 30.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));
static SEARCHES: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(30, 60));

const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=30")];

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    admit(&READS, &visitor, "api.too_many_requests_later")?;
    let answer = Box::pin(board(&engine, &guild_id)).await?;
    Ok((KEPT, json_text(answer)).into_response())
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: String,
}

pub async fn search(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    admit(&SEARCHES, &visitor, "api.too_many_requests_minute")?;
    let answer = Box::pin(find(&engine, &guild_id, &asked.q)).await?;
    Ok(json_text(answer))
}
