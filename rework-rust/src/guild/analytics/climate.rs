//! `GET /analytics/climate`: the mood of the server as AegisAI reads it, its
//! toxicity and its emotions, from its counters and never from the messages.
use std::ops::AddAssign;

use chrono::Datelike;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::IdenStatic;

use super::{
    Asked, discord_server, enter_paid_analysis, kept_or_read,
    periods::{Range, day_of_key, days_between, each_day, key},
    rounded, share, still_there,
};
use crate::{
    common::{format::merged, response::Failure},
    entities::{
        aegis_config as config, aegis_detection as detection, aegis_hourly_stat as stat,
        aegis_member_daily_stat as by_member,
    },
    guild::{access::InGuild, network::data_server},
};

const KEPT_SECONDS: u64 = 300;
const MOST_CHANNELS: u64 = 25;
const MOST_MEMBERS: u64 = 15;
const EMOTIONS: [&str; 6] = ["joy", "sad", "anger", "fear", "surprise", "neutral"];

/// What the counters add up to for a day or a channel, in the order
/// `summed` asks for them.
type Row = (
    String,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
);

#[derive(Clone, Copy, Default)]
struct Mood {
    analyzed: i64,
    toxic: i64,
    severe: i64,
    /// The scores added up, in thousandths.
    toxicity: i64,
    emotion_analyzed: i64,
    /// In the order of `EMOTIONS`.
    emotions: [i64; 6],
}

impl AddAssign for Mood {
    fn add_assign(&mut self, other: Self) {
        self.analyzed += other.analyzed;
        self.toxic += other.toxic;
        self.severe += other.severe;
        self.toxicity += other.toxicity;
        self.emotion_analyzed += other.emotion_analyzed;
        for (sum, count) in self.emotions.iter_mut().zip(other.emotions) {
            *sum += count;
        }
    }
}

/// The average toxicity in percent with one decimal, `None` of nothing.
fn average(toxicity: i64, analyzed: i64) -> Option<f64> {
    (analyzed > 0).then(|| rounded(toxicity as f64 / analyzed as f64) / 10.0)
}

impl Mood {
    fn of(row: Row) -> (String, Self) {
        let (name, analyzed, toxic, severe, toxicity, emotion_analyzed, a, b, c, d, e, f) = row;
        let mood = Self {
            analyzed,
            toxic,
            severe,
            toxicity,
            emotion_analyzed,
            emotions: [a, b, c, d, e, f],
        };
        (name, mood)
    }

    fn emotions(&self) -> Value {
        let emotions: Map<String, Value> = EMOTIONS
            .iter()
            .zip(self.emotions)
            .map(|(name, count)| (ToString::to_string(name), count.into()))
            .collect();
        Value::Object(emotions)
    }

    /// The most frequent emotion, the neutral one only when it is alone.
    fn dominant(&self) -> Option<&'static str> {
        let (neutral, others) = self.emotions.split_last()?;
        let mut best: Option<(&str, i64)> = None;
        for (name, count) in EMOTIONS.into_iter().zip(others) {
            if *count > best.map_or(0, |(_, most)| most) {
                best = Some((name, *count));
            }
        }
        best.map(|(name, _)| name)
            .or_else(|| (*neutral > 0).then_some("neutral"))
    }

    fn shown(&self) -> Value {
        json!({
            "analyzed": self.analyzed,
            "toxic": self.toxic,
            "severe": self.severe,
            "toxicRate": share(self.toxic, self.analyzed),
            "avgToxicity": average(self.toxicity, self.analyzed),
            "emotionAnalyzed": self.emotion_analyzed,
            "emotions": self.emotions(),
            "dominant": self.dominant(),
        })
    }

    fn of_day(&self, day: &str) -> Value {
        let counts = json!({
            "dateKey": day,
            "analyzed": self.analyzed,
            "toxic": self.toxic,
            "severe": self.severe,
            "toxicRate": share(self.toxic, self.analyzed),
            "avgToxicity": average(self.toxicity, self.analyzed),
        });
        merged([counts, self.emotions()])
    }
}

/// The counters from `start` to `end`, added up for each value of `by`.
fn summed(guild_id: &str, by: stat::Column, start: &str, end: &str) -> Select<stat::Entity> {
    [
        stat::Column::Analyzed,
        stat::Column::Toxic,
        stat::Column::Severe,
        stat::Column::ToxicityMilli,
        stat::Column::EmotionAnalyzed,
        stat::Column::Joy,
        stat::Column::Sad,
        stat::Column::Anger,
        stat::Column::Fear,
        stat::Column::Surprise,
        stat::Column::Neutral,
    ]
    .into_iter()
    .fold(
        counted(guild_id, start, end).column(by).group_by(by),
        |asked, counter| asked.column_as(counter.sum(), counter.as_str()),
    )
}

fn counted(guild_id: &str, start: &str, end: &str) -> Select<stat::Entity> {
    stat::Entity::find()
        .select_only()
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(stat::Column::DateKey.gte(start))
        .filter(stat::Column::DateKey.lte(end))
}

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
        let settings = config::Entity::find()
            .select_only()
            .columns([
                config::Column::Enabled,
                config::Column::ReviewThreshold,
                config::Column::AutoThreshold,
            ])
            .filter(config::Column::GuildId.eq(data_id))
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
        let (settings, by_day, by_hour, channels, members, detections) =
            tokio::try_join!(settings, by_day, by_hour, channels, members, detections)?;

        let days: HashMap<String, Mood> = by_day.into_iter().map(Mood::of).collect();
        let period = |first, last| {
            let mut total = Mood::default();
            let daily: Vec<Value> = each_day(first, last)
                .into_iter()
                .map(|day| {
                    let day = key(day);
                    let mood = days.get(&day).copied().unwrap_or_default();
                    total += mood;
                    mood.of_day(&day)
                })
                .collect();
            (total, daily)
        };
        let (total, daily) = period(range.start, range.end);
        let (total_before, daily_before) = period(range.previous_start, range.previous_end);

        // Monday first, by UTC hour.
        let mut grid = [[(0_i64, 0_i64, 0_i64); 24]; 7];
        for (day, hour, analyzed, toxic, anger) in by_hour {
            let (Some(day), Ok(hour)) = (day_of_key(&day), usize::try_from(hour)) else {
                continue;
            };
            let weekday = day.weekday().num_days_from_monday() as usize;
            if let Some(slot) = grid[weekday].get_mut(hour) {
                slot.0 += analyzed;
                slot.1 += toxic;
                slot.2 += anger;
            }
        }
        let grid: Vec<Vec<Value>> = grid
            .iter()
            .map(|hours| {
                hours
                    .iter()
                    .map(|(analyzed, toxic, anger)| {
                        json!({ "analyzed": analyzed, "toxic": toxic, "anger": anger })
                    })
                    .collect()
            })
            .collect();

        let channels: Vec<(String, Mood)> = channels.into_iter().map(Mood::of).collect();
        let curves = toxic_curves(db, guild_id, &range, &channels).await?;
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let channels: Vec<Value> = channels
            .iter()
            .zip(curves)
            .map(|((channel_id, mood), curve)| {
                let channel = server.and_then(|server| server.channel(channel_id));
                let named = json!({
                    "channelId": channel_id,
                    "name": channel.map(|channel| &channel.name),
                    "spark": curve,
                });
                merged([named, mood.shown()])
            })
            .collect();

        let ids: Vec<&str> = members.iter().map(|(id, ..)| id.as_str()).collect();
        let names = still_there(db, guild_id, &ids).await?;
        let members: Vec<Value> = members
            .iter()
            .map(|(user_id, analyzed, toxic, toxicity)| {
                let known = names.get(user_id);
                json!({
                    "userId": user_id,
                    "name": known.map(|known| &known.name),
                    "avatar": known.and_then(|known| known.avatar_url.as_ref()),
                    "analyzed": analyzed,
                    "toxic": toxic,
                    "toxicRate": share(*toxic, *analyzed),
                    "avgToxicity": average(*toxicity, *analyzed),
                })
            })
            .collect();
        let read = json!({
            "enabled": settings.is_some_and(|(enabled, ..)| enabled),
            "thresholds": settings
                .map(|(_, review, auto)| json!({ "review": review, "auto": auto })),
            "range": range.shown(),
            "current": total.shown(),
            "previous": total_before.shown(),
            "daily": daily,
            "previousDaily": daily_before,
            "heatmap": grid,
            "channels": channels,
            "members": members,
            "detections": of_detections(detections),
        });
        Ok((read, answered))
    })
    .await
}

/// The members with the most toxic messages: who, the messages read, the
/// toxic ones, their scores added up.
async fn most_toxic(
    db: &ADb,
    guild_id: &str,
    start: &str,
    end: &str,
) -> Result<Vec<(String, i64, i64, i64)>, DbErr> {
    use sea_query::ExprTrait;

    by_member::Entity::find()
        .select_only()
        .column(by_member::Column::UserId)
        .column_as(by_member::Column::Analyzed.sum(), "analyzed_sum")
        .column_as(by_member::Column::Toxic.sum(), "toxic_sum")
        .column_as(by_member::Column::ToxicityMilli.sum(), "toxicity_sum")
        .filter(by_member::Column::GuildId.eq(guild_id))
        .filter(by_member::Column::DateKey.gte(start))
        .filter(by_member::Column::DateKey.lte(end))
        .group_by(by_member::Column::UserId)
        .having(by_member::Column::Toxic.sum().gt(0))
        .order_by_desc(by_member::Column::Toxic.sum())
        .order_by_asc(by_member::Column::UserId)
        .limit(MOST_MEMBERS)
        .into_tuple()
        .all(db)
        .await
}

/// The toxic messages of each of the `channels`, day by day.
async fn toxic_curves(
    db: &ADb,
    guild_id: &str,
    range: &Range,
    channels: &[(String, Mood)],
) -> Result<Vec<Vec<i64>>, DbErr> {
    let days = usize::try_from(range.days).unwrap_or(0);
    let mut curves = vec![vec![0_i64; days]; channels.len()];
    if channels.is_empty() {
        return Ok(curves);
    }
    let (start, end) = range.keys();
    let ids = channels.iter().map(|(id, _)| id.as_str());
    let rows: Vec<(String, String, i64)> = counted(guild_id, &start, &end)
        .columns([stat::Column::ChannelId, stat::Column::DateKey])
        .column_as(stat::Column::Toxic.sum(), "toxic_sum")
        .filter(stat::Column::ChannelId.is_in(ids))
        .group_by(stat::Column::ChannelId)
        .group_by(stat::Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    for (channel_id, day, toxic) in rows {
        let channel = channels.iter().position(|(id, _)| *id == channel_id);
        let day = day_of_key(&day)
            .and_then(|day| usize::try_from(days_between(range.start, day) - 1).ok());
        if let (Some(channel), Some(day)) = (channel, day)
            && let Some(point) = curves[channel].get_mut(day)
        {
            *point = toxic;
        }
    }
    Ok(curves)
}

/// The messages reported, by kind and by what was decided, and the share
/// that were reported wrongly.
fn of_detections(detections: Vec<(String, String, i64)>) -> Value {
    let mut by_kind: HashMap<String, i64> = HashMap::new();
    let mut by_status: HashMap<String, i64> = HashMap::new();
    let mut total = 0;
    for (kind, status, found) in detections {
        *by_kind.entry(kind).or_default() += found;
        *by_status.entry(status).or_default() += found;
        total += found;
    }
    let of = |status: &str| by_status.get(status).copied().unwrap_or(0);
    let decided = of("CONFIRMED") + of("DISMISSED") + of("AUTO");
    json!({
        "falsePositiveRate": share(of("DISMISSED"), decided),
        "byKind": by_kind,
        "byStatus": by_status,
        "total": total,
    })
}
