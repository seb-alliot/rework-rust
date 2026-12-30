//! What was counted day by day, on the two weeks a rule may look at.
use std::ops::RangeInclusive;

use runique::{prelude::*, sea_orm::Condition};
use sea_query::{Asterisk, Func};

use crate::scheduled::alerts::rules::{Metric, days_before};
use entities_measures::{
    analytics_alert_rule::Model, channel_daily_stat as channel_day, guild_daily_stat as daily,
    member_daily_stat as member_day,
};

/// What was counted on each day that has something.
pub struct Days {
    pub at: NaiveDateTime,
    pub counted: HashMap<String, f64>,
}

impl Days {
    pub fn of(&self, days_ago: i64) -> Option<f64> {
        let day = days_before(self.at, days_ago).to_string();
        self.counted.get(&day).copied()
    }

    /// The mean of the days that have something.
    pub fn mean(&self, days_ago: RangeInclusive<i64>) -> Option<f64> {
        let known: Vec<f64> = days_ago.filter_map(|days_ago| self.of(days_ago)).collect();
        (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
    }
}

/// The two weeks over by then.
pub async fn by_the_day(
    db: &ADb,
    rule: &Model,
    metric: Metric,
    at: NaiveDateTime,
) -> Result<Days, DbErr> {
    let guild_id = rule.guild_id.as_str();
    let first = days_before(at, 14).to_string();
    let last = days_before(at, 1).to_string();
    let counted = match (metric, rule.channel_id.as_deref()) {
        (Metric::ActiveMembers, _) => {
            use member_day::{Column, Entity};
            let lines: Vec<(String, i64)> = Entity::find()
                .select_only()
                .column(Column::DateKey)
                .expr_as(Func::count(Expr::col(Asterisk)), "members")
                .filter(Column::GuildId.eq(guild_id))
                .filter(Column::DateKey.between(first, last))
                .filter(was_active())
                .group_by(Column::DateKey)
                .into_tuple()
                .all(db)
                .await?;
            let lines = lines.into_iter();
            lines.map(|(day, members)| (day, members as f64)).collect()
        }
        (Metric::Messages, Some(channel_id)) => {
            use channel_day::Entity;
            let lines = search!(Entity =>
                GuildId eq guild_id, ChannelId eq channel_id, DateKey range (first, last))
            .all(db)
            .await?;
            let lines = lines.into_iter();
            lines
                .map(|line| (line.date_key, line.messages_count.into()))
                .collect()
        }
        _ => {
            use daily::Entity;
            let lines = search!(Entity => GuildId eq guild_id, DateKey range (first, last))
                .all(db)
                .await?;
            let count = |line: &daily::Model| match metric {
                Metric::VoiceMinutes => line.voice_minutes,
                Metric::Joins => line.members_joined,
                Metric::Leaves => line.members_left,
                Metric::NetJoins => line.members_joined - line.members_left,
                Metric::Sanctions => line.sanctions_count,
                _ => line.messages_count,
            };
            let lines = lines.into_iter();
            lines
                .map(|line| {
                    let counted = count(&line).into();
                    (line.date_key, counted)
                })
                .collect()
        }
    };
    Ok(Days { at, counted })
}

fn was_active() -> Condition {
    use member_day::Column;

    Condition::any()
        .add(Column::MessagesCount.gt(0))
        .add(Column::VoiceMinutes.gt(0))
}

/// Who wrote or talked between two days, told by how long ago they were: each counts once.
pub async fn active_over(
    db: &ADb,
    guild_id: &str,
    at: NaiveDateTime,
    (first, last): (i64, i64),
) -> Result<f64, DbErr> {
    use member_day::{Column, Entity};

    let first = days_before(at, first).to_string();
    let last = days_before(at, last).to_string();
    let members: Option<i64> = Entity::find()
        .select_only()
        .expr_as(Func::count_distinct(Expr::col(Column::UserId)), "members")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.between(first, last))
        .filter(was_active())
        .into_tuple()
        .one(db)
        .await?;
    Ok(members.unwrap_or(0) as f64)
}
