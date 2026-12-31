//! `GET /analytics/conversation/responses`: how long a message waits for
//! someone else to answer, and how many never are, by day and by channel.
use std::ops::AddAssign;

use runique::prelude::*;

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{Range, ShownRange, each_day, key},
        scope::Scope,
    },
    remembered_channels::remembered,
    share,
};
use base_web::response::Failure;
use base_writing::format::rounded;
use entities_measures::channel_response_daily_stat::{Column, Entity};
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 300;
const MOST_CHANNELS: usize = 50;
/// The brackets of waiting: their name, and the seconds they go from and to.
const BRACKETS: [(&str, f64, f64); 5] = [
    ("under1m", 0.0, 60.0),
    ("under5m", 60.0, 300.0),
    ("under15m", 300.0, 900.0),
    ("under1h", 900.0, 3600.0),
    ("under6h", 3600.0, 21_600.0),
];

/// The answered, the unanswered, the seconds waited, then each bracket.
type Sums = (i64, i64, i64, i64, i64, i64, i64, i64);
/// The same with what they are added up by.
type SumsOf = (String, i64, i64, i64, i64, i64, i64, i64, i64);

#[derive(Clone, Copy, Default)]
pub(crate) struct Waits {
    answered: i64,
    unanswered: i64,
    seconds: i64,
    brackets: [i64; 5],
}

impl From<Sums> for Waits {
    fn from((answered, unanswered, seconds, a, b, c, d, e): Sums) -> Self {
        Self {
            answered,
            unanswered,
            seconds,
            brackets: [a, b, c, d, e],
        }
    }
}

impl AddAssign for Waits {
    fn add_assign(&mut self, other: Self) {
        self.answered += other.answered;
        self.unanswered += other.unanswered;
        self.seconds += other.seconds;
        for (sum, count) in self.brackets.iter_mut().zip(other.brackets) {
            *sum += count;
        }
    }
}

impl Waits {
    fn turns(&self) -> i64 {
        self.answered + self.unanswered
    }

    /// The middle wait in seconds, placed within its bracket.
    pub fn median(&self) -> Option<i64> {
        let total: i64 = self.brackets.iter().sum();
        let half = total as f64 / 2.0;
        let mut seen = 0.0;
        for ((_, from, to), count) in BRACKETS.iter().zip(self.brackets) {
            let count = count as f64;
            if count > 0.0 && seen + count >= half {
                return Some(rounded(from + (half - seen) / count * (to - from)) as i64);
            }
            seen += count;
        }
        None
    }

    /// How many are never answered, in percent.
    pub fn unanswered_share(&self) -> Option<f64> {
        share(self.unanswered, self.turns())
    }

    fn shown(&self) -> ShownWaits {
        let brackets = BRACKETS
            .iter()
            .zip(self.brackets)
            .map(|((name, ..), count)| WaitBracket { key: name, count })
            .collect();
        let average =
            (self.answered > 0).then(|| rounded(self.seconds as f64 / self.answered as f64) as i64);
        ShownWaits {
            turns: self.turns(),
            answered: self.answered,
            unanswered: self.unanswered,
            unanswered_rate: self.unanswered_share(),
            median_sec: self.median(),
            avg_sec: average,
            buckets: brackets,
        }
    }
}

/// The waits of the `days`, added up `by` channel or by day.
fn summed_waits(guild_id: &str, by: Column, (start, end): (String, String)) -> Select<Entity> {
    Entity::find()
        .select_only()
        .column(by)
        .column_as(Column::Answered.sum(), "answered")
        .column_as(Column::Unanswered.sum(), "unanswered")
        .column_as(Column::DelaySumSec.sum(), "seconds")
        .column_as(Column::Under1m.sum(), "under1m")
        .column_as(Column::Under5m.sum(), "under5m")
        .column_as(Column::Under15m.sum(), "under15m")
        .column_as(Column::Under1h.sum(), "under1h")
        .column_as(Column::Under6h.sum(), "under6h")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lte(end))
        .group_by(by)
}

fn named(sums: Vec<SumsOf>) -> impl Iterator<Item = (String, Waits)> {
    sums.into_iter()
        .map(|(name, a, b, c, d, e, f, g, h)| (name, Waits::from((a, b, c, d, e, f, g, h))))
}

/// The waits of each channel over the `days`, a thread apart from its channel.
pub(crate) async fn waits_by_channel(
    db: &ADb,
    guild_id: &str,
    days: (String, String),
) -> Result<Vec<(String, Waits)>, DbErr> {
    let found = summed_waits(guild_id, Column::ChannelId, days)
        .into_tuple::<SumsOf>()
        .all(db)
        .await?;
    Ok(named(found).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownResponseTimes<'a> {
    pub range: ShownRange,
    pub user_ignored: bool,
    pub total: ShownWaits,
    pub previous: ShownWaits,
    pub daily: Vec<ResponseTimeOfDay>,
    pub channels: Vec<ChannelWaits<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWaits {
    pub turns: i64,
    pub answered: i64,
    pub unanswered: i64,
    pub unanswered_rate: Option<f64>,
    pub median_sec: Option<i64>,
    pub avg_sec: Option<i64>,
    pub buckets: Vec<WaitBracket>,
}

#[derive(Serialize)]
pub struct WaitBracket {
    pub key: &'static str,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelWaits<'a> {
    pub channel_id: &'a str,
    pub name: Option<&'a str>,
    #[serde(flatten)]
    pub waits: ShownWaits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseTimeOfDay {
    pub date_key: String,
    pub median_sec: Option<i64>,
    pub unanswered_rate: Option<f64>,
    pub turns: i64,
}

/// `GET /analytics/conversation/responses`. The waits are counted by channel:
/// a filter of members is only told to be ignored.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    enter_paid_analysis(&engine.db, &member).await?;
    read_for(&engine, &member.guild_id, &asked).await
}

/// The same, once who asks may read it: a report has no member behind it.
pub(crate) async fn read_for(
    engine: &AEngine,
    guild_id: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let range = Range::asked(asked);
    let scope = Scope::asked(db, guild_id, asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:conversation:responses:{}",
        scope.cache_key(&range)
    );
    kept_or_read(engine, &cache_key, KEPT_SECONDS, async {
        let summed_by = |by: Column, days: (String, String)| {
            summed_waits(guild_id, by, days)
                .filter(scope.of_channels(Expr::col((Entity, Column::ChannelId))))
                .into_tuple::<SumsOf>()
                .all(db)
        };
        let (by_channel, by_day, before) = tokio::try_join!(
            summed_by(Column::ChannelId, range.keys()),
            summed_by(Column::DateKey, range.keys()),
            summed_by(Column::DateKey, range.previous_keys()),
        )?;
        let mut previous = Waits::default();
        for (_, waits) in named(before) {
            previous += waits;
        }
        let days: HashMap<String, Waits> = named(by_day).collect();

        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let mut total = Waits::default();
        // A thread counts for its channel.
        let by_channel: Vec<(String, Waits)> = named(by_channel).collect();
        let mut channels: HashMap<&str, Waits> = HashMap::new();
        for (channel_id, waits) in &by_channel {
            let around = server.map_or(channel_id.as_str(), |server| {
                server.channel_around(channel_id)
            });
            *channels.entry(around).or_default() += *waits;
            total += *waits;
        }
        let mut channels: Vec<(&str, Waits)> = channels
            .into_iter()
            .filter(|(_, waits)| waits.turns() > 0)
            .collect();
        channels.sort_by(|a, b| b.1.turns().cmp(&a.1.turns()).then_with(|| a.0.cmp(b.0)));
        channels.truncate(MOST_CHANNELS);
        let forgotten = channels.iter().map(|(id, _)| *id);
        let forgotten = forgotten
            .filter(|id| server.is_none_or(|server| server.channel(id).is_none()))
            .collect();
        let known = remembered(db, guild_id, forgotten).await?;
        let channels: Vec<_> = channels
            .into_iter()
            .map(|(channel_id, waits)| {
                let channel = server.and_then(|server| server.channel(channel_id));
                ChannelWaits {
                    channel_id,
                    name: channel
                        .map(|channel| channel.name.as_str())
                        .or_else(|| known.get(channel_id).map(|record| record.name.as_str())),
                    waits: waits.shown(),
                }
            })
            .collect();
        let daily: Vec<_> = each_day(range.start, range.end)
            .into_iter()
            .map(|day| {
                let day = key(day);
                let waits = days.get(&day).copied().unwrap_or_default();
                ResponseTimeOfDay {
                    date_key: day,
                    median_sec: waits.median(),
                    unanswered_rate: waits.unanswered_share(),
                    turns: waits.turns(),
                }
            })
            .collect();
        let read = ShownResponseTimes {
            range: range.shown(),
            user_ignored: scope.is_by_member(),
            total: total.shown(),
            previous: previous.shown(),
            daily,
            channels,
        };
        kept_if(&read, answered && scope.is_certain)
    })
    .await
}
