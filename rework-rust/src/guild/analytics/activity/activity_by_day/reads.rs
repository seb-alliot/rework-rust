//! What the database keeps of each day, for the channels and the members asked.
use runique::sea_orm::{Condition, ExprTrait};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Func, Order, Query as Statement, SelectStatement};

use crate::{
    activity::counters::{By, Counter, Metric, rows},
    reading::{
        periods::{Range, key},
        scope::Scope,
    },
};
use base_discord::server_content::server::Server;
use entities_measures::{
    channel_daily_stat as by_channel, guild_daily_stat as whole, member_daily_stat as by_member,
    message_content_daily_stat as by_both,
};

/// The channels read before their threads are gathered.
const CHANNELS_READ: u64 = 40;

#[derive(Clone, Copy, Default)]
pub(super) struct Counted {
    pub messages: i64,
    pub voice_minutes: i64,
}

/// What happened each day; a day nothing was kept of is missing.
pub(super) struct Days {
    pub days: HashMap<String, Counted>,
    pub has_voice: bool,
}

impl Days {
    pub fn of(&self, day: &str) -> Counted {
        self.days.get(day).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Moves {
    pub joined: i64,
    pub left: i64,
}

pub(super) struct Flow(HashMap<String, Moves>);

impl Flow {
    pub fn of(&self, day: &str) -> Moves {
        self.0.get(day).copied().unwrap_or_default()
    }
}

pub(super) struct Reading<'a> {
    pub db: &'a ADb,
    pub guild_id: &'a str,
    pub scope: &'a Scope,
}

impl Reading<'_> {
    fn counter(&self, metric: Metric) -> Option<Counter> {
        if self.scope.is_by_channel() {
            Counter::of_channels(metric, self.scope)
        } else {
            Counter::of_members(metric, self.scope)
        }
    }

    pub async fn each_day(&self, first: NaiveDate, last: NaiveDate) -> Result<Days, DbErr> {
        if !self.scope.is_by_channel() && !self.scope.is_by_member() {
            return self.each_day_of_server(first, last).await;
        }
        let mut days: HashMap<String, Counted> = HashMap::new();
        let mut has_voice = false;
        for metric in [Metric::Messages, Metric::Voice] {
            let Some(counter) = self.counter(metric) else {
                continue;
            };
            let sums = counter.sums(
                self.guild_id,
                self.scope,
                &(key(first), key(last)),
                &[By::Day],
            );
            for (day, sum) in rows::<(String, i64)>(self.db, &sums).await? {
                let counted = days.entry(day).or_default();
                match metric {
                    Metric::Messages => counted.messages = sum,
                    Metric::Voice => counted.voice_minutes = sum,
                }
            }
            has_voice = metric == Metric::Voice;
        }
        Ok(Days { days, has_voice })
    }

    async fn each_day_of_server(&self, first: NaiveDate, last: NaiveDate) -> Result<Days, DbErr> {
        let days = search!(whole::Entity =>
            GuildId eq self.guild_id, DateKey gte key(first), DateKey lte key(last))
        .into_select()
        .select_only()
        .columns([
            whole::Column::DateKey,
            whole::Column::MessagesCount,
            whole::Column::VoiceMinutes,
        ])
        .into_tuple::<(String, i32, i32)>()
        .all(self.db)
        .await?;
        let days = days
            .into_iter()
            .map(|(day, messages, voice)| {
                let counted = Counted {
                    messages: messages.into(),
                    voice_minutes: voice.into(),
                };
                (day, counted)
            })
            .collect();
        Ok(Days {
            days,
            has_voice: true,
        })
    }

    /// The members who came and left, of the whole server.
    pub async fn flow(&self, first: NaiveDate, last: NaiveDate) -> Result<Flow, DbErr> {
        let days = search!(whole::Entity =>
            GuildId eq self.guild_id, DateKey gte key(first), DateKey lte key(last))
        .into_select()
        .select_only()
        .columns([
            whole::Column::DateKey,
            whole::Column::MembersJoined,
            whole::Column::MembersLeft,
        ])
        .into_tuple::<(String, i32, i32)>()
        .all(self.db)
        .await?;
        let moves = days.into_iter().map(|(day, joined, left)| {
            let moves = Moves {
                joined: joined.into(),
                left: left.into(),
            };
            (day, moves)
        });
        Ok(Flow(moves.collect()))
    }

    /// The members who wrote or spoke, each counted once; by channel, only
    /// what they wrote is known.
    fn active_members(&self, first: NaiveDate, last: NaiveDate) -> SelectStatement {
        let mut active = Statement::select();
        let member = Expr::col(by_both::Column::UserId);
        if self.scope.is_by_channel() {
            active
                .from(by_both::Entity)
                .cond_where(Condition::all().add(Expr::col(by_both::Column::Messages).gt(0)))
                .cond_where(
                    self.scope
                        .of_channels(Expr::col(by_both::Column::ChannelId)),
                );
        } else {
            let did = Condition::any()
                .add(Expr::col(by_member::Column::MessagesCount).gt(0))
                .add(Expr::col(by_member::Column::VoiceMinutes).gt(0));
            active.from(by_member::Entity).cond_where(did);
        }
        active
            .cond_where(self.scope.of_members(member))
            .and_where(Expr::col(by_both::Column::GuildId).eq(self.guild_id))
            .and_where(Expr::col(by_both::Column::DateKey).gte(key(first)))
            .and_where(Expr::col(by_both::Column::DateKey).lte(key(last)));
        active
    }

    pub async fn active(&self, first: NaiveDate, last: NaiveDate) -> Result<i64, DbErr> {
        let mut active = self.active_members(first, last);
        active.expr(Func::count_distinct(Expr::col(by_both::Column::UserId)));
        let counted: Vec<i64> = rows(self.db, &active).await?;
        Ok(counted.first().copied().unwrap_or(0))
    }

    pub async fn active_each_day(
        &self,
        first: NaiveDate,
        last: NaiveDate,
    ) -> Result<HashMap<String, i64>, DbErr> {
        let mut active = self.active_members(first, last);
        active
            .column(by_both::Column::DateKey)
            .expr(Func::count_distinct(Expr::col(by_both::Column::UserId)))
            .group_by_col(by_both::Column::DateKey);
        let days: Vec<(String, i64)> = rows(self.db, &active).await?;
        Ok(days.into_iter().collect())
    }

    /// The channels written in the most, whoever wrote there.
    pub async fn busy_channels(&self, range: &Range) -> Result<Vec<(String, i64)>, DbErr> {
        let (first, last) = range.keys();
        let sum = || Expr::from(Func::sum(Expr::col(by_channel::Column::MessagesCount)));
        let busy = Statement::select()
            .column(by_channel::Column::ChannelId)
            .expr(sum())
            .from(by_channel::Entity)
            .and_where(Expr::col(by_channel::Column::GuildId).eq(self.guild_id))
            .and_where(Expr::col(by_channel::Column::DateKey).gte(first))
            .and_where(Expr::col(by_channel::Column::DateKey).lte(last))
            .cond_where(
                self.scope
                    .of_channels(Expr::col(by_channel::Column::ChannelId)),
            )
            .group_by_col(by_channel::Column::ChannelId)
            .order_by_expr(sum(), Order::Desc)
            .limit(CHANNELS_READ)
            .to_owned();
        rows(self.db, &busy).await
    }

    /// What each channel did on `days`; `None` for the voice of some members.
    pub async fn channels_on(
        &self,
        metric: Metric,
        days: &[&str],
    ) -> Result<Option<Vec<(String, String, i64)>>, DbErr> {
        let (Some(first), Some(last)) = (days.iter().min(), days.iter().max()) else {
            return Ok(Some(Vec::new()));
        };
        let Some(counter) = Counter::of_channels(metric, self.scope) else {
            return Ok(None);
        };
        let between = (String::from(*first), String::from(*last));
        let by = [By::Day, By::Channel];
        let mut sums = counter.sums(self.guild_id, self.scope, &between, &by);
        Counter::among(&mut sums, By::Day, days);
        rows(self.db, &sums).await.map(Some)
    }
}

/// The sums of the channels, the threads with theirs, the highest first.
pub(super) fn folded<'a>(
    server: Option<&'a Server>,
    sums: &'a [(String, i64)],
) -> Vec<(&'a str, i64)> {
    let mut channels: Vec<(&str, i64)> = Vec::new();
    let mut place_of: HashMap<&str, usize> = HashMap::new();
    for (id, sum) in sums {
        let id = server.map_or(id.as_str(), |server| server.channel_around(id));
        let place = *place_of.entry(id).or_insert_with(|| {
            channels.push((id, 0));
            channels.len() - 1
        });
        channels[place].1 += sum;
    }
    channels.sort_by_key(|(_, sum)| std::cmp::Reverse(*sum));
    channels
}
