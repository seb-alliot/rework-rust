//! The days, the arrivals and the newcomers of the period, read in the database.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, Query as Statement};

use super::{
    AGE_LIMITS, MOST_ARRIVALS,
    arrivals::{Arrival, Day, Newcomers, days},
};
use crate::{
    activity::counters::rows,
    reading::periods::{Range, days_long},
};
use entities_measures::{guild_daily_stat as day, guild_invite as link, member_invite as arrival};
use entities_servers::member_profile as profile;

pub(super) struct Rows {
    pub(super) now: HashMap<String, Day>,
    pub(super) before: HashMap<String, Day>,
    pub(super) arrivals: Vec<Arrival>,
    /// How many each inviter brought over the period before.
    pub(super) brought_before: Vec<(String, i64)>,
    /// The links someone named: the code, then the name.
    pub(super) labels: Vec<(String, String)>,
    pub(super) newcomers: Newcomers,
    pub(super) bots: Option<i32>,
}

pub(super) async fn read_rows(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    range: &Range,
) -> Result<Rows, DbErr> {
    let (from, over) = range.instants();
    let (from_before, over_before) = range.previous_instants();
    let arrivals = arrival::Entity::find()
        .select_only()
        .columns([
            arrival::Column::InviteCode,
            arrival::Column::InviterId,
            arrival::Column::InviterTag,
            arrival::Column::JoinedAt,
            arrival::Column::LeftAt,
        ])
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::JoinedAt.gte(from))
        .filter(arrival::Column::JoinedAt.lt(over))
        .limit(MOST_ARRIVALS)
        .into_tuple::<Arrival>()
        .all(db);
    let brought_before = arrival::Entity::find()
        .select_only()
        .column(arrival::Column::InviterId)
        .column_as(arrival::Column::Id.count(), "joined")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::JoinedAt.gte(from_before))
        .filter(arrival::Column::JoinedAt.lt(over_before))
        .filter(arrival::Column::InviterId.is_not_null())
        .group_by(arrival::Column::InviterId)
        .into_tuple::<(String, i64)>()
        .all(db);
    // A link without a label needs no line.
    let labels = link::Entity::find()
        .select_only()
        .columns([link::Column::Code, link::Column::SourceLabel])
        .filter(link::Column::GuildId.eq(guild_id))
        .filter(link::Column::SourceLabel.is_not_null())
        .into_tuple::<(String, String)>()
        .all(db);
    // The bots are counted each day: Discord's own count holds them.
    let bots = day::Entity::find()
        .select_only()
        .column(day::Column::TotalBots)
        .filter(day::Column::GuildId.eq(guild_id))
        .order_by_desc(day::Column::DateKey)
        .into_tuple::<i32>()
        .one(db);
    let (now, before, arrivals, brought_before, labels, newcomers, bots) = tokio::try_join!(
        days(db, guild_id, range.keys()),
        days(db, guild_id, range.previous_keys()),
        arrivals,
        brought_before,
        labels,
        newcomers(db, data_id, range),
        bots,
    )?;
    Ok(Rows {
        now,
        before,
        arrivals,
        brought_before,
        labels,
        newcomers,
        bots,
    })
}

/// The newcomers of the period: the age of their account, those who went
/// through the welcome, those gone within a day.
async fn newcomers(db: &ADb, data_id: &str, range: &Range) -> Result<Newcomers, DbErr> {
    use profile::Column;
    let (from, over) = range.instants();
    let read = profile::Entity::find()
        .select_only()
        .columns([
            Column::AccountCreatedAt,
            Column::GuildJoinedAt,
            Column::GuildLeftAt,
            Column::OnboardingCompletedAt,
        ])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::IsBot.eq(false))
        .filter(Column::GuildJoinedAt.gte(from))
        .filter(Column::GuildJoinedAt.lt(over))
        .limit(MOST_ARRIVALS)
        .into_query();
    let date = |column: Column| Expr::col(("newcomer", column));
    let between = |first: Column, last: Column| date(last).sub(date(first));
    let count = || Func::count(Expr::col(Asterisk));
    let shorter =
        |length: Expr, days: i64| count().filter(Condition::all().add(length.lt(days_long(days))));
    let mut counts = Statement::select();
    counts
        .expr_as(count(), "came")
        .expr_as(Func::count(date(Column::OnboardingCompletedAt)), "welcomed")
        .expr_as(
            shorter(between(Column::GuildJoinedAt, Column::GuildLeftAt), 1),
            "left_at_once",
        )
        .expr_as(Func::count(date(Column::AccountCreatedAt)), "aged");
    for (days, name) in AGE_LIMITS
        .into_iter()
        .zip(["a_day", "a_week", "a_month", "a_year"])
    {
        let age = between(Column::AccountCreatedAt, Column::GuildJoinedAt);
        counts.expr_as(shorter(age, days), name);
    }
    counts.from_subquery(read, "newcomer");
    type Counts = (i64, i64, i64, i64, i64, i64, i64, i64);
    let counts: Vec<Counts> = rows(db, &counts).await?;
    let (came, welcomed, left_at_once, aged, a_day, a_week, a_month, a_year) =
        counts.first().copied().unwrap_or_default();
    Ok(Newcomers {
        came,
        younger: [a_day, a_week, a_month, a_year],
        aged,
        welcomed,
        left_at_once,
    })
}
