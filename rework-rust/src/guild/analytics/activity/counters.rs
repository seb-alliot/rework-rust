//! The daily counters of messages and voice, added up by day, by channel or
//! by member, from the table that holds them for the scope asked.
use runique::sea_orm::{Condition, TryGetableMany};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{DynIden, ExprTrait, Func, IntoIden, Query as Statement, SelectStatement};

use crate::{
    Asked,
    reading::{
        periods::{key, text_asked},
        scope::Scope,
    },
};
use entities_measures::{
    channel_daily_stat as by_channel, member_daily_stat as by_member,
    message_content_daily_stat as by_both,
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Metric {
    Messages,
    Voice,
}

impl Metric {
    pub fn asked(asked: &Asked) -> Self {
        match text_asked(asked, "metric") {
            Some("voice") => Self::Voice,
            _ => Self::Messages,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Voice => "voice",
        }
    }
}

/// What the counters are added up by.
#[derive(Clone, Copy)]
pub(crate) enum By {
    Day,
    Channel,
    Member,
}

impl By {
    /// The three tables give these columns the same name.
    pub fn column(self) -> DynIden {
        match self {
            Self::Day => by_both::Column::DateKey.into_iden(),
            Self::Channel => by_both::Column::ChannelId.into_iden(),
            Self::Member => by_both::Column::UserId.into_iden(),
        }
    }
}

pub(crate) struct Counter {
    table: DynIden,
    value: DynIden,
    has_channels: bool,
    has_members: bool,
}

impl Counter {
    /// The table that tells what each member did; `None` for the voice of
    /// some channels, which isn't kept by member.
    pub fn of_members(metric: Metric, scope: &Scope) -> Option<Self> {
        if scope.is_by_channel() {
            return Self::of_both(metric);
        }
        Some(Self {
            table: by_member::Entity.into_iden(),
            value: match metric {
                Metric::Messages => by_member::Column::MessagesCount.into_iden(),
                Metric::Voice => by_member::Column::VoiceMinutes.into_iden(),
            },
            has_channels: false,
            has_members: true,
        })
    }

    /// The table that tells what happened in each channel; `None` for the
    /// voice of some members, which isn't kept by channel.
    pub fn of_channels(metric: Metric, scope: &Scope) -> Option<Self> {
        if scope.is_by_member() {
            return Self::of_both(metric);
        }
        Some(Self {
            table: by_channel::Entity.into_iden(),
            value: match metric {
                Metric::Messages => by_channel::Column::MessagesCount.into_iden(),
                Metric::Voice => by_channel::Column::VoiceMinutes.into_iden(),
            },
            has_channels: true,
            has_members: false,
        })
    }

    fn of_both(metric: Metric) -> Option<Self> {
        (metric == Metric::Messages).then(|| Self {
            table: by_both::Entity.into_iden(),
            value: by_both::Column::Messages.into_iden(),
            has_channels: true,
            has_members: true,
        })
    }

    /// The sum of the counter from the first key of `days` to the last, for
    /// each value of the columns `by`, in their order and before the sum.
    pub fn sums(
        &self,
        guild_id: &str,
        scope: &Scope,
        days: &(String, String),
        by: &[By],
    ) -> SelectStatement {
        let mut sums = Statement::select();
        for one in by {
            sums.column(one.column()).group_by_col(one.column());
        }
        sums.expr_as(self.sum(), "total")
            .from(self.table.clone())
            .and_where(Expr::col(by_both::Column::GuildId).eq(guild_id))
            .and_where(Expr::col(By::Day.column()).gte(days.0.as_str()))
            .and_where(Expr::col(By::Day.column()).lte(days.1.as_str()));
        if self.has_channels {
            sums.cond_where(scope.of_channels(Expr::col(By::Channel.column())));
        }
        if self.has_members {
            sums.cond_where(scope.of_members(Expr::col(By::Member.column())));
        }
        sums
    }

    pub fn sum(&self) -> Expr {
        Func::sum(Expr::col(self.value.clone())).into()
    }

    /// Narrows `sums` to some values of a column.
    pub fn among(sums: &mut SelectStatement, by: By, ids: &[&str]) {
        sums.and_where(Expr::col(by.column()).is_in(ids.iter().copied()));
    }
}

/// The rows of a query, each as a tuple in the order of its columns.
pub(crate) async fn rows<T: TryGetableMany>(
    db: &ADb,
    query: &SelectStatement,
) -> Result<Vec<T>, DbErr> {
    db.query_all(query)
        .await?
        .iter()
        .map(|row| row.try_get_many_by_index())
        .collect()
}

/// The members who wrote or spoke between two days, each counted once.
pub(crate) async fn active_members(
    db: &ADb,
    guild_id: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<i64, DbErr> {
    let was_active = Condition::any()
        .add(by_member::Column::MessagesCount.gt(0))
        .add(by_member::Column::VoiceMinutes.gt(0));
    let counted = by_member::Entity::find()
        .select_only()
        .column_as(
            Expr::col(by_member::Column::UserId).count_distinct(),
            "members",
        )
        .filter(by_member::Column::GuildId.eq(guild_id))
        .filter(by_member::Column::DateKey.gte(key(from)))
        .filter(by_member::Column::DateKey.lte(key(to)))
        .filter(was_active)
        .into_tuple::<i64>()
        .one(db)
        .await?;
    Ok(counted.unwrap_or(0))
}
