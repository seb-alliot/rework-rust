//! What the counters and the voice sessions add up to for a category.
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Func, Query as Statement, SelectStatement};

use crate::channels::channel_tree::{Activity, Days};
use entities_measures::{channel_daily_stat as by_channel, guild_daily_stat as whole};
use entities_protection::dc_voice_session as session;

/// The messages and the voice of the `channels`, by day.
pub(super) async fn by_day(
    db: &ADb,
    guild_id: &str,
    channels: &[&str],
    (start, end): Days,
) -> Result<HashMap<String, Activity>, DbErr> {
    let days: Vec<(String, i64, i64)> = by_channel::Entity::find()
        .select_only()
        .column(by_channel::Column::DateKey)
        .column_as(by_channel::Column::MessagesCount.sum(), "messages")
        .column_as(by_channel::Column::VoiceMinutes.sum(), "minutes")
        .filter(by_channel::Column::GuildId.eq(guild_id))
        .filter(by_channel::Column::DateKey.gte(start))
        .filter(by_channel::Column::DateKey.lte(end))
        .filter(by_channel::Column::ChannelId.is_in(channels.iter().copied()))
        .group_by(by_channel::Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    let days = days.into_iter().map(|(day, messages, voice_minutes)| {
        let activity = Activity {
            messages,
            voice_minutes,
        };
        (day, activity)
    });
    Ok(days.collect())
}

/// The messages and the voice of the whole server.
pub(super) async fn of_server(
    db: &ADb,
    guild_id: &str,
    (start, end): Days,
) -> Result<Activity, DbErr> {
    let sums: Option<(Option<i64>, Option<i64>)> = whole::Entity::find()
        .select_only()
        .column_as(whole::Column::MessagesCount.sum(), "messages")
        .column_as(whole::Column::VoiceMinutes.sum(), "minutes")
        .filter(whole::Column::GuildId.eq(guild_id))
        .filter(whole::Column::DateKey.gte(start))
        .filter(whole::Column::DateKey.lte(end))
        .into_tuple()
        .one(db)
        .await?;
    let (messages, voice_minutes) = sums.unwrap_or_default();
    Ok(Activity {
        messages: messages.unwrap_or(0),
        voice_minutes: voice_minutes.unwrap_or(0),
    })
}

/// The minutes each member spoke, by the day they came: each session of
/// `heard` rounded to the minute, a half going up, none for one still open.
pub(super) fn minutes_by_day(heard: SelectStatement) -> SelectStatement {
    // Here only: elsewhere its methods would hide those of the numbers.
    use sea_query::ExprTrait;

    let of_session = |column: session::Column| Expr::col(("heard", column));
    let stayed = of_session(session::Column::LeftAt).sub(of_session(session::Column::JoinedAt));
    let seconds = Func::cust("date_part").args([Expr::val("epoch"), stayed]);
    let minutes = Expr::expr(seconds).div(Expr::val(60.0)).add(Expr::val(0.5));
    let minutes = Func::greatest([Expr::expr(Func::cust("floor").arg(minutes)), Expr::val(0.0)]);
    let whole = Func::coalesce([Expr::expr(Func::sum(Expr::expr(minutes))), Expr::val(0.0)]);
    Statement::select()
        .expr(of_session(session::Column::UserId))
        .expr_as(
            of_session(session::Column::JoinedAt).cast_as("date"),
            "day_joined",
        )
        .expr_as(Expr::expr(whole).cast_as("bigint"), "minutes")
        .from_subquery(heard, "heard")
        .group_by_col(("heard", session::Column::UserId))
        .group_by_col("day_joined")
        .to_owned()
}
