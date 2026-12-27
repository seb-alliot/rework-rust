//! `GET /analytics/activity/rankings`: the members or the channels with the
//! most messages or voice, each with its small curve.
mod channel_ranking;
mod ranking;

use runique::{
    axum::{body::Body, http},
    prelude::*,
};

use super::counters::{Counter, Metric};
use crate::{
    Asked, enter_to_read, kept_if, kept_or_read,
    reading::{
        periods::{Range, leading_whole_number, text_asked},
        scope::Scope,
    },
};
use base_bot::relay::forward_to_bot;
use base_web::response::Failure;
use guild_core::access::InGuild;
use ranking::{RankedItem, Ranking};

const USUAL_LISTED: i64 = 10;

const MOST_LISTED: i64 = 500;

/// More members are read than shown: the bots and the unknown are taken out
/// afterwards.
const READ_AHEAD: u64 = 50;

const KEPT_SECONDS: u64 = 120;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRankings<'a> {
    pub available: bool,
    pub metric: &'a str,
    pub dimension: &'a str,
    pub total: i64,
    pub prev_total: i64,
    pub items: Vec<RankedItem>,
}

/// `GET /analytics/activity/rankings?dimension=&metric=&limit=&includeBots=`.
/// Filtered by role, tag or tenure, it is the bot's to answer.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    if scope.is_by_group {
        return Ok(forward_to_bot(request).await);
    }
    let metric = Metric::asked(&asked);
    let of_channels = text_asked(&asked, "dimension") == Some("channels");
    let dimension = if of_channels { "channels" } else { "members" };
    let limit = text_asked(&asked, "limit")
        .and_then(leading_whole_number)
        .filter(|limit| *limit != 0)
        .unwrap_or(USUAL_LISTED);
    let with_bots = text_asked(&asked, "includeBots") == Some("1");

    let cache_key = format!(
        "guild:{guild_id}:analytics:rankings:{}:{}:{dimension}:{limit}:{}",
        scope.cache_key(&range),
        metric.name(),
        if with_bots { "b" } else { "" }
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let counter = if of_channels {
            Counter::of_channels(metric, &scope)
        } else {
            Counter::of_members(metric, &scope)
        };
        let is_counted = counter.is_some();
        let (total, before, items, is_whole) = match counter {
            Some(counter) => {
                let ranking = Ranking {
                    db,
                    guild_id,
                    range: &range,
                    scope: &scope,
                    counter,
                    listed: usize::try_from(limit.clamp(1, MOST_LISTED)).unwrap_or(1),
                };
                if of_channels {
                    ranking.channels().await?
                } else {
                    ranking.members(with_bots).await?
                }
            }
            None => (0, 0, Vec::new(), true),
        };
        let read = ShownRankings {
            available: is_counted,
            metric: metric.name(),
            dimension,
            total,
            prev_total: before,
            items,
        };
        kept_if(&read, is_whole && scope.is_certain)
    })
    .await
}
