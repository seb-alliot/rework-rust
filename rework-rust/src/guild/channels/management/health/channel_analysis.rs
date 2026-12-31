//! Each text channel judged on its latest days: for
//! `GET /api/dashboard/guilds/{guild_id}/channel-health/analyse`, for `/channelhealth` and
//! for the bot every night.
use runique::{aliases::ADb, prelude::*};

use super::channel_health::{Doing, enter};
use base_database::db::now;
use base_discord::server_content::server::{self, kind};
use base_web::response::Failure;
use base_writing::{format::rounded, sent_values::Filled};
use entities_channels::channel_health_config as settings;
use entities_measures::{channel_daily_stat as stat, guild_hourly_stat as hourly};
use guild_analytics::activity::activity_heatmap::{reading_zone, slot_of};
use guild_core::access::Own;

const KEY: &str = "%Y-%m-%d";

/// What was counted in a channel, day after day.
#[derive(Default)]
struct Counted {
    name: String,
    messages: i64,
    authors: Vec<i32>,
    by_day: Vec<i32>,
}

fn mean(values: &[i32]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let sum: i64 = values.iter().copied().map(i64::from).sum();
    sum as f64 / values.len() as f64
}

fn to_cents(number: f64) -> f64 {
    rounded(number * 100.0) / 100.0
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum State {
    Overloaded,
    Underused,
    Dead,
    Healthy,
}

impl State {
    /// As the dashboard, the assistants and the automations read it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Overloaded => "OVERLOADED",
            Self::Underused => "UNDERUSED",
            Self::Dead => "DEAD",
            Self::Healthy => "HEALTHY",
        }
    }
}

/// How the second half of the days compares to the first.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Trend {
    Up,
    Down,
    Stable,
}

/// The state of a channel, and how sure of it the bot is, in percent.
fn channel_state(settings: &settings::Model, by_day: f64, authors: f64) -> (State, Option<f64>) {
    let by_hour = by_day / 24.0;
    let too_many = f64::from(settings.overload_msg_per_hour) / 24.0;
    let too_few = f64::from(settings.dead_msg_per_week) / 7.0;
    let few = f64::from(settings.underused_msg_per_day);
    // A threshold of zero divides zero by zero: there is no confidence to
    // give, and the bot answers `null`.
    let sure = |base: f64, more: f64, most: f64| {
        (!more.is_nan()).then(|| (base + rounded(more)).min(most))
    };
    if by_hour >= too_many && authors >= f64::from(settings.overload_unique_users) {
        (
            State::Overloaded,
            sure(60.0, by_hour / too_many * 15.0, 95.0),
        )
    } else if by_day <= too_few {
        (
            State::Dead,
            sure(70.0, (1.0 - by_day / too_few) * 20.0, 95.0),
        )
    } else if by_day <= few && authors <= f64::from(settings.underused_unique_users) {
        (
            State::Underused,
            sure(50.0, (1.0 - by_day / few) * 30.0, 90.0),
        )
    } else {
        (State::Healthy, Some(50.0))
    }
}

fn trend(by_day: &[i32]) -> Trend {
    let (first, second) = by_day.split_at(by_day.len() / 2);
    let (first, second) = (mean(first), mean(second));
    if second > first * 1.2 {
        Trend::Up
    } else if second < first * 0.8 {
        Trend::Down
    } else {
        Trend::Stable
    }
}

/// The hour of the day with the most messages, on the clocks of the server.
async fn busiest_hour(db: &ADb, guild_id: &str, since: &str) -> Result<usize, DbErr> {
    let hours = search!(hourly::Entity => GuildId eq guild_id, DateKey gte since)
        .into_select()
        .select_only()
        .columns([
            hourly::Column::DateKey,
            hourly::Column::Hour,
            hourly::Column::MessagesCount,
        ])
        .into_tuple::<(String, i32, i32)>()
        .all(db);
    let (hours, zone) = tokio::try_join!(hours, reading_zone(db, guild_id, None))?;
    let mut messages = [0_i64; 24];
    for (day, hour, count) in hours {
        let day = NaiveDate::parse_from_str(&day, KEY).ok();
        let hour = u32::try_from(hour).ok();
        let instant = day
            .zip(hour)
            .and_then(|(day, hour)| day.and_hms_opt(hour, 0, 0));
        if let Some(instant) = instant {
            let (_, _, hour) = slot_of(instant, zone);
            messages[hour] += i64::from(count);
        }
    }
    // The first one of those that have as many.
    let most = messages.iter().max().copied().unwrap_or(0);
    Ok(messages
        .iter()
        .position(|count| *count == most)
        .unwrap_or(0))
}

/// The channels from the busiest one, then those in each state.
#[derive(Default, Serialize)]
struct JudgedChannels<'a> {
    channels: &'a [JudgedChannel],
    overloaded: Vec<&'a JudgedChannel>,
    underused: Vec<&'a JudgedChannel>,
    dead: Vec<&'a JudgedChannel>,
    healthy: Vec<&'a JudgedChannel>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisAnswer<'a> {
    guild_id: &'a str,
    analysis_date: String,
    period_days: i32,
    #[serde(flatten)]
    judged: JudgedChannels<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgedChannel {
    pub channel_id: String,
    pub channel_name: String,
    pub status: State,
    pub avg_msg_per_hour: f64,
    pub avg_msg_per_day: f64,
    pub unique_users_avg: f64,
    pub total_messages: i64,
    pub peak_hour: usize,
    pub confidence: Option<i64>,
    pub trend: Trend,
}

/// The channels of a server judged on their latest days, from the busiest one.
pub struct Analysis {
    pub settings: settings::Model,
    pub channels: Vec<JudgedChannel>,
    judged_at: NaiveDateTime,
}

impl Analysis {
    pub fn in_state(&self, wanted: State) -> Vec<&JudgedChannel> {
        let found = self.channels.iter();
        found.filter(|channel| channel.status == wanted).collect()
    }

    /// As the dashboard and the assistants of the MCP server read it.
    pub fn shown(&self) -> AnalysisAnswer<'_> {
        AnalysisAnswer {
            guild_id: &self.settings.guild_id,
            analysis_date: self.judged_at.format(KEY).to_string(),
            period_days: self.settings.analysis_period_days,
            judged: JudgedChannels {
                channels: &self.channels,
                overloaded: self.in_state(State::Overloaded),
                underused: self.in_state(State::Underused),
                dead: self.in_state(State::Dead),
                healthy: self.in_state(State::Healthy),
            },
        }
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let judged = judge(&engine.db, &member.guild_id).await?;
    Ok(match &judged {
        Some(analysis) => Json(analysis.shown()).into_response(),
        None => Json(JudgedChannels::default()).into_response(),
    })
}

/// Judges the channels of a server; `None` when it doesn't have them judged, when no message
/// was counted, or when Discord doesn't know the server.
pub async fn judge(db: &ADb, guild_id: &str) -> Result<Option<Analysis>, Failure> {
    let saved = search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(settings) = saved.filter(|settings| settings.enabled) else {
        return Ok(None);
    };

    let period = settings.analysis_period_days;
    let today = now();
    let since = today
        .checked_sub_signed(runique::chrono::TimeDelta::days(i64::from(period)))
        .unwrap_or(today)
        .format(KEY)
        .to_string();
    let days = search!(stat::Entity =>
        GuildId eq guild_id, DateKey gte since.as_str(), asc DateKey)
    .into_select()
    .select_only()
    .columns([
        stat::Column::ChannelId,
        stat::Column::MessagesCount,
        stat::Column::UniqueAuthors,
    ])
    .into_tuple::<(String, i32, i32)>()
    .all(db);
    let (days, busiest_hour) = tokio::try_join!(days, busiest_hour(db, guild_id, &since))?;
    if days.is_empty() {
        return Ok(None);
    }
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(None);
    };

    let left_out = settings.excluded_channel_ids.as_deref().unwrap_or_default();
    let archives = settings.archive_category_id.filled();
    let mut channels: HashMap<String, Counted> = HashMap::new();
    for (channel_id, messages, authors) in days {
        let channel = server
            .channel(&channel_id)
            .filter(|channel| channel.kind == kind::TEXT)
            // One already archived would be found dead every night.
            .filter(|channel| archives.is_none() || channel.parent_id() != archives);
        let Some(channel) = channel.filter(|_| !left_out.contains(&channel_id)) else {
            continue;
        };
        let counted = channels.entry(channel_id).or_insert_with(|| Counted {
            name: channel.name.clone(),
            ..Default::default()
        });
        counted.messages += i64::from(messages);
        counted.by_day.push(messages);
        if authors > 0 {
            counted.authors.push(authors);
        }
    }

    let mut channels: Vec<(String, Counted)> = channels.into_iter().collect();
    channels.sort_by(|(id, one), (other_id, other)| {
        let by_messages = other.messages.cmp(&one.messages);
        by_messages.then_with(|| id.cmp(other_id))
    });
    let channels: Vec<JudgedChannel> = channels
        .into_iter()
        .map(|(channel_id, counted)| {
            let by_day = counted.messages as f64 / f64::from(period.max(1));
            let authors = mean(&counted.authors);
            let (status, confidence) = channel_state(&settings, by_day, authors);
            JudgedChannel {
                channel_id,
                channel_name: counted.name,
                status,
                avg_msg_per_hour: to_cents(by_day / 24.0),
                avg_msg_per_day: to_cents(by_day),
                unique_users_avg: to_cents(authors),
                total_messages: counted.messages,
                peak_hour: busiest_hour,
                confidence: confidence.map(|sure| sure as i64),
                trend: trend(&counted.by_day),
            }
        })
        .collect();
    Ok(Some(Analysis {
        settings,
        channels,
        judged_at: today,
    }))
}
