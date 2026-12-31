//! `GET /ranked/global`: the members with the most prestige points over every
//! server that takes part, themselves included unless they left it.
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    sea_orm::QueryTrait,
};
use sea_query::Order;

use super::{Doing, enter, ladder, leaderboard::PICTURE};
use base_database::db::create_or_change;
use base_discord_people::identities;
use base_redis::shared_with_bot::{forget_key, keep, kept};
use base_web::response::Failure;
use base_writing::sent_values::number_in;
use entities_progression::{
    ranked_config as settings,
    ranked_member::{ActiveModel, Column, Entity},
};
use guild_core::{
    access::Own,
    leaderboards::{all_with_identity, members_of},
    network::data_server_of,
};

/// Where the bot and this server keep it, and for how many seconds: it reads
/// every server.
pub(super) const KEPT_UNDER: &str = "ranked:global_leaderboard";
const KEPT_SECONDS: u64 = 300;
const MOST_KEPT: u64 = 100;
const USUAL_SHOWN: usize = 25;

#[derive(Deserialize)]
pub struct Asked {
    limit: Option<String>,
}

/// How many of `total` lines are shown, as JavaScript's `slice(0, limit)`: a
/// negative number leaves out the last ones.
fn shown_line_count(total: usize, limit: Option<&str>) -> usize {
    let Some(limit) = limit else {
        return Ord::min(USUAL_SHOWN, total);
    };
    let limit = number_in(limit).unwrap_or(0.0).trunc();
    if limit < 0.0 {
        total.saturating_sub(-limit as usize)
    } else {
        Ord::min(limit as usize, total)
    }
}

async fn ranking(db: &ADb) -> Result<Vec<Value>, DbErr> {
    // A private server doesn't show its members in a public ranking.
    let taking_part = settings::Entity::find()
        .select_only()
        .column(settings::Column::GuildId)
        .filter(settings::Column::Enabled.eq(true))
        .filter(settings::Column::GlobalLeaderboard.eq(true))
        .into_query();
    let rows: Vec<(String, i64, i64)> = Entity::find()
        .select_only()
        .column(Column::UserId)
        .column_as(Column::Rp.sum(), "points")
        .column_as(Column::GuildId.count(), "servers")
        .filter(Column::GuildId.in_subquery(taking_part))
        .filter(Column::GlobalOptOut.eq(false))
        .filter(Column::Rp.gt(0))
        .group_by(Column::UserId)
        .order_by(Column::Rp.sum(), Order::Desc)
        .limit(MOST_KEPT)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .zip(1_i64..)
        .map(|((user_id, points, servers), rank)| {
            // The ladders of the servers can't be compared: the usual one is used.
            let climb = ladder::place_on_ladder(points, &ladder::USUAL_LADDER);
            json!({
                "rank": rank,
                "userId": user_id,
                "rp": points,
                "guilds": servers,
                "tier": climb.tier,
            })
        })
        .collect())
}

/// The whole ranking, as kept for a few minutes.
async fn lines(engine: &AEngine) -> Result<Vec<Value>, DbErr> {
    if let Some(Value::Array(lines)) = kept(engine, KEPT_UNDER).await {
        return Ok(lines);
    }
    let lines = ranking(&engine.db).await?;
    keep(engine, KEPT_UNDER, &lines, KEPT_SECONDS).await;
    Ok(lines)
}

/// A member of the ranking.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub rank: i64,
    pub user_id: String,
    pub rp: i64,
    /// How many servers the points come from.
    pub guilds: i64,
    pub tier: NamedTier,
}

#[derive(Deserialize)]
pub struct NamedTier {
    pub name: String,
}

/// The `most` first members.
pub async fn first(engine: &AEngine, most: usize) -> Result<Vec<Line>, DbErr> {
    let lines = lines(engine).await?.into_iter().take(most);
    lines
        .map(|line| serde_json::from_value(line).map_err(|error| DbErr::Json(error.to_string())))
        .collect()
}

/// Shows a member of a server in the ranking, or leaves them out of it.
pub async fn show(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    is_shown: bool,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let choice = ActiveModel {
        guild_id: Set(data_server_of(db, guild_id, Entity).await),
        user_id: Set(user_id.to_string()),
        global_opt_out: Set(!is_shown),
        ..Default::default()
    };
    create_or_change(db, choice, &[Column::GuildId, Column::UserId]).await?;
    forget_key(engine, KEPT_UNDER).await;
    Ok(())
}

#[derive(Serialize)]
pub struct LeaderboardAnswer {
    pub leaderboard: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let mut lines = lines(&engine).await?;
    lines.truncate(shown_line_count(lines.len(), asked.limit.as_deref()));
    // Someone who isn't on this server stays an identifier.
    let known = identities::of_members(db, &member.guild_id, &members_of(&lines), PICTURE).await;
    let leaderboard = all_with_identity(lines, &known.unwrap_or_default());
    Ok(Json(LeaderboardAnswer { leaderboard }).into_response())
}
