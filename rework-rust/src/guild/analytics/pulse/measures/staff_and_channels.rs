//! What the staff and the channels add to the measures: tickets, answers, alerts.
use runique::chrono::NaiveDate;
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::HABIT_DAYS;
use crate::{
    discord_server,
    reading::periods::{key, moved, start_of_day},
};
use base_database::data_server::data_server_of;
use base_discord::server_content::server::kind;
use entities_channels::{
    channel_health_alert as health,
    channel_health_alert::{ChannelHealthAlertStatus, ChannelHealthAlertType},
};
use entities_measures::{
    channel_daily_stat as channel_day, channel_response_daily_stat as responses,
};
use entities_protection::aegis_member_daily_stat as tone;
use entities_support::ticket::{self, TicketStatus};
use sea_query::{Asterisk, Func};

/// The tickets still open when `date` ended, and those closed on it. A
/// request refused never became a ticket, and never closes.
pub(super) async fn tickets(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
) -> Result<(i64, i64), DbErr> {
    use ticket::{Column, Entity};
    let (start, end) = (start_of_day(date), start_of_day(moved(date, 1)));
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let still_open = Condition::all()
        .add(Column::Status.ne(TicketStatus::Rejected))
        .add(Column::CreatedAt.lt(end))
        .add(
            Condition::any()
                .add(Column::ClosedAt.is_null())
                .add(Column::ClosedAt.gte(end)),
        );
    let closed = Condition::all()
        .add(Column::ClosedAt.gte(start))
        .add(Column::ClosedAt.lt(end));
    let data_id = data_server_of(db, guild_id, Entity).await;
    let counts = Entity::find()
        .select_only()
        .expr_as(count(still_open), "still_open")
        .expr_as(count(closed), "closed")
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counts.unwrap_or_default())
}

/// The channels told to split, archive or merge, and left as they are.
pub(super) async fn health_alerts(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<i64, DbErr> {
    use health::{Column, Entity};
    let count = Entity::find()
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)), "alerts")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq(ChannelHealthAlertStatus::Pending))
        .filter(Column::Kind.is_in([
            ChannelHealthAlertType::SplitSuggested,
            ChannelHealthAlertType::ArchiveSuggested,
            ChannelHealthAlertType::MergeSuggested,
        ]))
        .filter(Column::CreatedAt.lt(start_of_day(moved(date, 1))))
        .into_tuple()
        .one(db)
        .await?;
    Ok(count.unwrap_or(0))
}

/// The questions of a day answered, those within a quarter of an hour, and
/// those left alone.
pub(super) type Answers = (i64, i64, i64);

/// The answers of each day from `first` to `last` that has any.
pub(super) async fn answers(
    db: &ADb,
    guild_id: &str,
    (first, last): (NaiveDate, NaiveDate),
) -> Result<HashMap<String, Answers>, DbErr> {
    use responses::{Column, Entity};
    type Sums = (String, i64, i64, i64, i64, i64);
    let sums: Vec<Sums> = Entity::find()
        .select_only()
        .column(Column::DateKey)
        .column_as(Column::Answered.sum(), "answered_sum")
        .column_as(Column::Unanswered.sum(), "unanswered_sum")
        .column_as(Column::Under1m.sum(), "under_1m_sum")
        .column_as(Column::Under5m.sum(), "under_5m_sum")
        .column_as(Column::Under15m.sum(), "under_15m_sum")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.between(key(first), key(last)))
        .group_by(Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    Ok(sums
        .into_iter()
        .map(|(day, answered, unanswered, one, five, fifteen)| {
            (day, (answered, one + five + fifteen, unanswered))
        })
        .collect())
}

/// The messages of a day Aegis read, and those it found toxic.
pub(super) type Toxicity = (i64, i64);

/// What Aegis read on each day from `first` to `last`.
pub(super) async fn toxicity(
    db: &ADb,
    guild_id: &str,
    (first, last): (NaiveDate, NaiveDate),
) -> Result<HashMap<String, Toxicity>, DbErr> {
    use tone::{Column, Entity};
    let sums: Vec<(String, i64, i64)> = Entity::find()
        .select_only()
        .column(Column::DateKey)
        .column_as(Column::Analyzed.sum(), "analyzed_sum")
        .column_as(Column::Toxic.sum(), "toxic_sum")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.between(key(first), key(last)))
        .group_by(Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    Ok(sums
        .into_iter()
        .map(|(day, analyzed, toxic)| (day, (analyzed, toxic)))
        .collect())
}

/// The channels where people write, voice ones included; without Discord,
/// those the counters saw.
pub(super) async fn channels(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<i64, DbErr> {
    use channel_day::{Column, Entity};
    let (server, _) = discord_server(guild_id).await;
    let written_in = server.as_ref().as_ref().map_or(0, |server| {
        let kinds = [kind::TEXT, kind::ANNOUNCEMENT, kind::VOICE, kind::STAGE];
        let channels = server.channels.iter();
        channels
            .filter(|channel| kinds.contains(&channel.kind))
            .count()
    });
    if written_in > 0 {
        return Ok(i64::try_from(written_in).unwrap_or(i64::MAX));
    }
    let seen = Entity::find()
        .select_only()
        .expr_as(
            Func::count_distinct(Expr::col(Column::ChannelId)),
            "channels",
        )
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(date, -HABIT_DAYS))))
        .filter(Column::DateKey.lte(key(date)))
        .into_tuple()
        .one(db)
        .await?;
    Ok(seen.unwrap_or(0))
}
