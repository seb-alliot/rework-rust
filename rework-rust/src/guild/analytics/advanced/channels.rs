//! The channels that rise and fall, and those the same members share.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{
    Asterisk, CommonTableExpression, Func, JoinType, Order, Query as Statement, WithClause,
};

use super::{Reading, change, days_ago, key_days_ago};
use base::common::database::db::read_column;
use entities_measures::{channel_daily_stat as stat, message_log as message};
use entities_servers::guild;

/// Below this many messages in a month, a channel is too quiet to tell.
const FEWEST_MESSAGES: i64 = 20;
const SHOWN: usize = 5;
const MOST_SHARED: u64 = 12;

pub async fn read(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let recording = read_column::<guild::Entity, bool>(
        reading.db,
        guild::Column::MessageLoggingEnabled,
        (guild::Column::Id, reading.guild_id),
    );
    let (trends, recording) = tokio::try_join!(trends(reading), recording)?;
    let shared = if recording.unwrap_or(false) {
        shared_members(reading).await?
    } else {
        json!({ "available": false, "channels": [], "matrix": [] })
    };
    let rising: Vec<&Value> = trends.iter().take(SHOWN).collect();
    let falling: Vec<&Value> = trends.iter().rev().take(SHOWN).collect();
    Ok(json!({
        "trends": { "rising": rising, "falling": falling },
        "coActivation": shared,
    }))
}

/// The messages of each channel over fifteen days against the fifteen
/// before, the fastest growing first.
async fn trends(reading: &Reading<'_>) -> Result<Vec<Value>, DbErr> {
    let middle = key_days_ago(15);
    let messages = || Func::sum(Expr::col(stat::Column::MessagesCount));
    let when = |days: Expr| messages().filter(Condition::all().add(days));
    let rows: Vec<(String, Option<i64>, Option<i64>)> = stat::Entity::find()
        .select_only()
        .column(stat::Column::ChannelId)
        .expr_as(when(stat::Column::DateKey.gte(middle.as_str())), "recent")
        .expr_as(when(stat::Column::DateKey.lt(middle.as_str())), "previous")
        .filter(stat::Column::GuildId.eq(reading.guild_id))
        .filter(stat::Column::DateKey.gte(key_days_ago(30)))
        .group_by(stat::Column::ChannelId)
        .having(stat::Column::MessagesCount.sum().gt(FEWEST_MESSAGES))
        .order_by_asc(stat::Column::ChannelId)
        .into_tuple()
        .all(reading.db)
        .await?;
    let mut trends: Vec<(i64, Value)> = rows
        .into_iter()
        .map(|(channel_id, recent, previous)| {
            let (recent, previous) = (recent.unwrap_or(0), previous.unwrap_or(0));
            let moved = change(recent as f64, previous as f64);
            let shown = json!({
                "channelId": channel_id,
                "recent": recent,
                "previous": previous,
                "changePct": moved,
            });
            (moved, shown)
        })
        .collect();
    trends.sort_by_key(|(moved, _)| std::cmp::Reverse(*moved));
    Ok(trends.into_iter().map(|(_, shown)| shown).collect())
}

/// Among the twelve busiest channels, how many members wrote in both of each
/// pair over thirty days.
async fn shared_members(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let recorded = || {
        message::Entity::find()
            .select_only()
            .filter(message::Column::GuildId.eq(reading.guild_id))
            .filter(message::Column::CreatedAt.gte(days_ago(30)))
            .filter(message::Column::IsBot.eq(false))
    };
    let busiest = recorded()
        .column(message::Column::ChannelId)
        .group_by(message::Column::ChannelId)
        .order_by_desc(message::Column::Id.count())
        .order_by_asc(message::Column::ChannelId)
        .limit(MOST_SHARED)
        .into_query();
    let authors = recorded()
        .columns([message::Column::AuthorId, message::Column::ChannelId])
        .filter(message::Column::ChannelId.in_subquery(busiest))
        .distinct()
        .into_query();
    let authors = CommonTableExpression::new()
        .table_name("authors")
        .query(authors)
        .to_owned();
    let channel = |side: &'static str| Expr::col((side, message::Column::ChannelId));
    let pairs = Statement::select()
        .expr_as(channel("one"), "one_id")
        .expr_as(channel("other"), "other_id")
        .expr_as(Func::count(Expr::col(Asterisk)), "shared")
        .from_as("authors", "one")
        .join_as(
            JoinType::InnerJoin,
            "authors",
            "other",
            Condition::all()
                .add(
                    Expr::col(("one", message::Column::AuthorId))
                        .equals(("other", message::Column::AuthorId)),
                )
                .add(channel("one").lt(channel("other"))),
        )
        .group_by_columns([
            ("one", message::Column::ChannelId),
            ("other", message::Column::ChannelId),
        ])
        .order_by_expr(channel("one"), Order::Asc)
        .order_by_expr(channel("other"), Order::Asc)
        .to_owned()
        .with(WithClause::new().cte(authors).to_owned());

    let mut channels: Vec<String> = Vec::new();
    let mut pairs_read: Vec<(usize, usize, i64)> = Vec::new();
    for row in reading.db.query_all(&pairs).await? {
        let (one, other, shared): (String, String, i64) = row.try_get_many_by_index()?;
        let mut place_of = |id: String| match channels.iter().position(|known| *known == id) {
            Some(place) => place,
            None => {
                channels.push(id);
                channels.len() - 1
            }
        };
        pairs_read.push((place_of(one), place_of(other), shared));
    }
    let mut matrix = vec![vec![0_i64; channels.len()]; channels.len()];
    for (one, other, shared) in pairs_read {
        matrix[one][other] = shared;
        matrix[other][one] = shared;
    }
    Ok(json!({ "available": true, "channels": channels, "matrix": matrix }))
}
