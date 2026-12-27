//! Who the others answer and call, and how fast someone called comes.
use runique::prelude::{serde_json::json, *};
use sea_orm::{ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, JoinType, Order, Query as Statement};

use super::{Reading, days_ago, median, profiles};
use crate::{Found, reading::periods::days_long, rounded, to_keep};
use base_database::db::read_column;
use base_web::response::Failure;
use entities_measures::message_log as message;
use entities_servers::guild;

const READ_DAYS: i64 = 30;
const MOST_CENTRAL: u64 = 15;
/// The mentions measured.
const MOST_CALLS: u64 = 5000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSocialMember<'a> {
    pub user_id: &'a str,
    pub name: &'a str,
    pub avatar_url: Option<&'a String>,
    pub replies_received: i64,
    pub mentions_received: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSocial<'a> {
    pub available: bool,
    pub centrality: Vec<ListedSocialMember<'a>>,
    pub ping_reaction: PingReaction,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingReaction {
    pub median_seconds: Option<i64>,
    pub samples: usize,
}

pub(super) async fn read(reading: &Reading<'_>) -> Result<Found, Failure> {
    let recording: Option<bool> = read_column::<guild::Entity, _>(
        reading.db,
        guild::Column::MessageLoggingEnabled,
        (guild::Column::Id, reading.guild_id),
    )
    .await?;
    if !recording.unwrap_or(false) {
        return to_keep(&json!({ "available": false }));
    }
    let (central, delays) = tokio::try_join!(most_central(reading), answer_delays(reading))?;
    let ids: Vec<&str> = central.iter().map(|(id, ..)| id.as_str()).collect();
    let known = profiles(reading, &ids, false).await?;
    let central: Vec<_> = central
        .iter()
        .map(|(user_id, replies, mentions)| {
            let profile = known.get(user_id);
            ListedSocialMember {
                user_id,
                name: profile
                    .and_then(|known| known.name.as_ref())
                    .unwrap_or(user_id),
                avatar_url: profile.and_then(|known| known.avatar_url.as_ref()),
                replies_received: *replies,
                mentions_received: *mentions,
            }
        })
        .collect();
    let samples = delays.len();
    to_keep(&ShownSocial {
        available: true,
        centrality: central,
        ping_reaction: PingReaction {
            median_seconds: median(delays),
            samples,
        },
    })
}

/// The messages people wrote over the last thirty days.
fn recent_messages(reading: &Reading<'_>) -> Select<message::Entity> {
    message::Entity::find()
        .select_only()
        .filter(message::Column::GuildId.eq(reading.guild_id))
        .filter(message::Column::CreatedAt.gte(days_ago(READ_DAYS)))
        .filter(message::Column::IsBot.eq(false))
}

/// One line for each member a message mentions.
fn each_mentioned() -> Expr {
    Func::cust("unnest")
        .arg(Expr::col(message::Column::MentionedUserIds))
        .into()
}

/// The members who receive the most answers and mentions: who, the answers,
/// the mentions.
async fn most_central(reading: &Reading<'_>) -> Result<Vec<(String, i64, i64)>, DbErr> {
    let count = || Func::count(Expr::col(Asterisk));
    let replies = recent_messages(reading)
        .expr_as(Expr::col(message::Column::RepliedToAuthorId), "member")
        .expr_as(count(), "received")
        .filter(message::Column::RepliedToAuthorId.is_not_null())
        .group_by(Expr::col("member"))
        .into_query();
    let mentions = recent_messages(reading)
        .expr_as(each_mentioned(), "member")
        .expr_as(count(), "received")
        .group_by(Expr::col("member"))
        .into_query();
    let received =
        |kind: &'static str| Func::coalesce([Expr::col((kind, "received")), Expr::val(0)]);
    let ranking = Statement::select()
        .expr_as(
            Func::coalesce([
                Expr::col(("replies", "member")),
                Expr::col(("mentions", "member")),
            ]),
            "member",
        )
        .expr_as(received("replies"), "replies")
        .expr_as(received("mentions"), "mentions")
        .from_subquery(replies, "replies")
        .join_subquery(
            JoinType::FullOuterJoin,
            mentions,
            "mentions",
            Expr::col(("replies", "member")).equals(("mentions", "member")),
        )
        .order_by_expr(
            Expr::expr(received("replies")).add(received("mentions")),
            Order::Desc,
        )
        .order_by_expr(Expr::col("member"), Order::Asc)
        .limit(MOST_CENTRAL)
        .to_owned();
    reading
        .db
        .query_all(&ranking)
        .await?
        .iter()
        .map(|row| row.try_get_many_by_index())
        .collect()
}

/// For each mention, the seconds before the member's next message in the same
/// channel; a mention left a day without one isn't counted.
async fn answer_delays(reading: &Reading<'_>) -> Result<Vec<i64>, DbErr> {
    let calls = recent_messages(reading)
        .columns([message::Column::ChannelId, message::Column::CreatedAt])
        .expr_as(each_mentioned(), "mentioned")
        .into_query();
    let called_at = || Expr::col(("called", message::Column::CreatedAt));
    let of_answer = |column: message::Column| Expr::col((message::Entity, column));
    let next_message = message::Entity::find()
        .select_only()
        .column(message::Column::CreatedAt)
        .filter(message::Column::GuildId.eq(reading.guild_id))
        .filter(of_answer(message::Column::AuthorId).equals(("called", "mentioned")))
        .filter(
            of_answer(message::Column::ChannelId).equals(("called", message::Column::ChannelId)),
        )
        .filter(of_answer(message::Column::CreatedAt).gt(called_at()))
        .filter(of_answer(message::Column::CreatedAt).lt(called_at().add(days_long(1))))
        .order_by_asc(message::Column::CreatedAt)
        .limit(1)
        .into_query();
    let waited = Expr::col(("answer", message::Column::CreatedAt)).sub(called_at());
    let delays = Statement::select()
        .expr_as(
            Func::cust("date_part").args([Expr::val("epoch"), waited]),
            "seconds",
        )
        .from_subquery(calls, "called")
        .join_lateral(JoinType::InnerJoin, next_message, "answer", Expr::val(true))
        .limit(MOST_CALLS)
        .to_owned();
    reading
        .db
        .query_all(&delays)
        .await?
        .iter()
        .map(|row| {
            let seconds: f64 = row.try_get("", "seconds")?;
            Ok(rounded(seconds) as i64)
        })
        .collect()
}
