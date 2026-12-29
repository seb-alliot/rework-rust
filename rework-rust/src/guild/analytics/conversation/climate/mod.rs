//! `GET /analytics/climate`: the mood of the server as AegisAI reads it, its
//! toxicity, its emotions and its topics, from its counters and never from the messages.
mod mood;
mod topics;
mod toxicity;

use runique::chrono::Datelike;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    Asked, discord_server, enter_paid_analysis, identities_still_there, kept_if, kept_or_read,
    reading::periods::{Range, ShownRange, day_of_key, each_day, key},
    share,
};
use base_web::response::Failure;
use entities_protection::{
    aegis_config as config, aegis_detection as detection, aegis_hourly_stat as stat,
};
use guild_core::{access::InGuild, network::data_server};
use mood::{Mood, MoodOfDay, Row, ShownMood, average, counted, summed};
use topics::{ShownTopics, TopicCounts};
use toxicity::{ShownDetections, most_toxic, of_detections, toxic_curves};

const KEPT_SECONDS: u64 = 300;

const MOST_CHANNELS: u64 = 25;

const MOST_MEMBERS: u64 = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownClimate<'a> {
    pub enabled: bool,
    pub thresholds: Option<ShownThresholds>,
    pub range: ShownRange,
    pub current: ShownMood,
    pub previous: ShownMood,
    pub daily: Vec<MoodOfDay>,
    pub previous_daily: Vec<MoodOfDay>,
    pub heatmap: ClimateGrid,
    pub topics: ShownTopics<'a>,
    pub channels: Vec<ChannelClimate<'a>>,
    pub members: Vec<ListedClimateMember<'a>>,
    pub detections: ShownDetections,
}

#[derive(Serialize)]
pub struct ShownThresholds {
    pub review: i32,
    pub auto: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelClimate<'a> {
    pub channel_id: &'a str,
    pub name: Option<&'a str>,
    /// The toxic messages, day by day.
    pub spark: Vec<i64>,
    #[serde(flatten)]
    pub mood: ShownMood,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedClimateMember<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a String>,
    pub avatar: Option<&'a String>,
    pub analyzed: i64,
    pub toxic: i64,
    pub toxic_rate: Option<f64>,
    pub avg_toxicity: Option<f64>,
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct ClimateGridCell {
    pub analyzed: i64,
    pub toxic: i64,
    pub anger: i64,
}

/// By day of the week, Monday first, then by UTC hour.
type ClimateGrid = [[ClimateGridCell; 24]; 7];

/// `GET /analytics/climate`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:climate:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let Counted {
            settings,
            by_day,
            by_hour,
            channels,
            members,
            detections,
            topics,
        } = Counted::read(db, guild_id, &data_id, &range).await?;

        let days: HashMap<String, Mood> = by_day.into_iter().map(Mood::of).collect();
        let period = |first, last| {
            let mut total = Mood::default();
            let daily: Vec<_> = each_day(first, last)
                .into_iter()
                .map(|day| {
                    let day = key(day);
                    let mood = days.get(&day).copied().unwrap_or_default();
                    total += mood;
                    mood.of_day(day)
                })
                .collect();
            (total, daily)
        };
        let (total, daily) = period(range.start, range.end);
        let (total_before, daily_before) = period(range.previous_start, range.previous_end);

        let channels: Vec<(String, Mood)> = channels.into_iter().map(Mood::of).collect();
        let curves = toxic_curves(db, guild_id, &range, &channels).await?;
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let channels: Vec<_> = channels
            .iter()
            .zip(curves)
            .map(|((channel_id, mood), curve)| {
                let channel = server.and_then(|server| server.channel(channel_id));
                ChannelClimate {
                    channel_id,
                    name: channel.map(|channel| channel.name.as_str()),
                    spark: curve,
                    mood: mood.shown(),
                }
            })
            .collect();

        let ids: Vec<&str> = members.iter().map(|(id, ..)| id.as_str()).collect();
        let names = identities_still_there(db, guild_id, &ids).await?;
        let members: Vec<_> = members
            .iter()
            .map(|(user_id, analyzed, toxic, toxicity)| {
                let known = names.get(user_id);
                ListedClimateMember {
                    user_id,
                    name: known.map(|known| &known.name),
                    avatar: known.and_then(|known| known.avatar_url.as_ref()),
                    analyzed: *analyzed,
                    toxic: *toxic,
                    toxic_rate: share(*toxic, *analyzed),
                    avg_toxicity: average(*toxicity, *analyzed),
                }
            })
            .collect();
        let read = ShownClimate {
            enabled: settings.is_some_and(|(enabled, ..)| enabled),
            thresholds: settings.map(|(_, review, auto)| ShownThresholds { review, auto }),
            range: range.shown(),
            current: total.shown(),
            previous: total_before.shown(),
            daily,
            previous_daily: daily_before,
            heatmap: grid_of(by_hour),
            topics: topics.shown(&range, server),
            channels,
            members,
            detections: of_detections(detections),
        };
        kept_if(&read, answered)
    })
    .await
}

/// What the counters of AegisAI hold for a period.
struct Counted {
    /// Whether it reads the messages, and its two thresholds.
    settings: Option<(bool, i32, i32)>,
    /// Those of the period before too.
    by_day: Vec<Row>,
    /// The day, the hour, then the messages read, the toxic ones, the angry
    /// ones.
    by_hour: Vec<(String, i32, i64, i64, i64)>,
    channels: Vec<Row>,
    members: Vec<(String, i64, i64, i64)>,
    detections: Vec<(String, String, i64)>,
    topics: TopicCounts,
}

impl Counted {
    async fn read(db: &ADb, guild_id: &str, data_id: &str, range: &Range) -> Result<Self, DbErr> {
        let (start, end) = range.keys();
        let settings = search!(config::Entity => GuildId eq data_id)
            .into_select()
            .select_only()
            .columns([
                config::Column::Enabled,
                config::Column::ReviewThreshold,
                config::Column::AutoThreshold,
            ])
            .into_tuple::<(bool, i32, i32)>()
            .one(db);
        // The totals are those of the days, added up below.
        let (first_before, _) = range.previous_keys();
        let by_day = summed(guild_id, stat::Column::DateKey, &first_before, &end)
            .into_tuple::<Row>()
            .all(db);
        // Read by day, not by day of the week: the database would have to
        // take the days out of their text.
        let by_hour = counted(guild_id, &start, &end)
            .columns([stat::Column::DateKey, stat::Column::Hour])
            .column_as(stat::Column::Analyzed.sum(), "analyzed_sum")
            .column_as(stat::Column::Toxic.sum(), "toxic_sum")
            .column_as(stat::Column::Anger.sum(), "anger_sum")
            .group_by(stat::Column::DateKey)
            .group_by(stat::Column::Hour)
            .into_tuple::<(String, i32, i64, i64, i64)>()
            .all(db);
        let channels = summed(guild_id, stat::Column::ChannelId, &start, &end)
            .order_by_desc(stat::Column::Toxic.sum())
            .order_by_desc(stat::Column::Analyzed.sum())
            .order_by_asc(stat::Column::ChannelId)
            .limit(MOST_CHANNELS)
            .into_tuple::<Row>()
            .all(db);
        let members = most_toxic(db, guild_id, &start, &end);
        let (from, over) = range.instants();
        let detections = detection::Entity::find()
            .select_only()
            .columns([detection::Column::Kind, detection::Column::Status])
            .column_as(detection::Column::Id.count(), "found")
            .filter(detection::Column::GuildId.eq(guild_id))
            .filter(detection::Column::CreatedAt.gte(from))
            .filter(detection::Column::CreatedAt.lt(over))
            .group_by(detection::Column::Kind)
            .group_by(detection::Column::Status)
            .into_tuple::<(String, String, i64)>()
            .all(db);
        // Unlike the other counters, a network shares them.
        let topics = TopicCounts::read(db, data_id, range);
        let (settings, by_day, by_hour, channels, members, detections, topics) = tokio::try_join!(
            settings, by_day, by_hour, channels, members, detections, topics
        )?;
        Ok(Self {
            settings,
            by_day,
            by_hour,
            channels,
            members,
            detections,
            topics,
        })
    }
}

fn grid_of(by_hour: Vec<(String, i32, i64, i64, i64)>) -> ClimateGrid {
    let mut grid = ClimateGrid::default();
    for (day, hour, analyzed, toxic, anger) in by_hour {
        let (Some(day), Ok(hour)) = (day_of_key(&day), usize::try_from(hour)) else {
            continue;
        };
        let weekday = day.weekday().num_days_from_monday() as usize;
        if let Some(cell) = grid[weekday].get_mut(hour) {
            cell.analyzed += analyzed;
            cell.toxic += toxic;
            cell.anger += anger;
        }
    }
    grid
}
