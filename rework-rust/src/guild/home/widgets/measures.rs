//! What is measured day after day: the health score of the server, its boosts
//! and the tone of its messages.
use chrono::TimeDelta;
use runique::prelude::{serde_json::Value, *};

use super::{Reading, Section, WINDOW_DAYS, percent, server_state::counted};
use base_database::db::read_column;
use entities_measures::pulse_snapshot as pulse_of_day;
use entities_progression::{boost_event, guild_boost_snapshot as boosts_of_day};
use entities_protection::{aegis_config, aegis_hourly_stat as tone};

/// The key of the day `days` ago.
fn day_key(days: i64) -> String {
    let day = Utc::now().date_naive() - TimeDelta::days(days);
    day.format("%Y-%m-%d").to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pulse {
    has_data: bool,
    score: Option<i32>,
    trend: Option<String>,
    trend_delta: i32,
    alert_count: usize,
    history: Vec<i32>,
}

pub(super) async fn pulse(reading: &Reading<'_>) -> Section<Pulse> {
    use pulse_of_day::{Column, Entity};
    let days: Vec<(i32, String, i32, Option<Value>)> = Entity::find()
        .select_only()
        .columns([
            Column::Score,
            Column::Trend,
            Column::TrendDelta,
            Column::Alerts,
        ])
        .filter(Column::GuildId.eq(reading.guild_id))
        .order_by_desc(Column::DateKey)
        .limit(WINDOW_DAYS as u64)
        .into_tuple()
        .all(&reading.engine.db)
        .await?;
    let latest = days.first();
    let alerts = latest
        .and_then(|(.., alerts)| alerts.as_ref()?.as_array())
        .map_or(0, Vec::len);
    Ok(Pulse {
        has_data: latest.is_some(),
        score: latest.map(|day| day.0),
        trend: latest.map(|day| day.1.clone()),
        trend_delta: latest.map_or(0, |day| day.2),
        alert_count: alerts,
        history: days.iter().rev().map(|day| day.0).collect(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boosts {
    has_data: bool,
    tier: Option<i32>,
    boost_count: Option<i32>,
    booster_count: Option<i32>,
    delta: Option<i32>,
    lost_recently: i64,
}

pub(super) async fn boosts(reading: &Reading<'_>) -> Section<Boosts> {
    use boosts_of_day::{Column, Entity};
    let db = &reading.engine.db;
    let latest = || {
        Entity::find()
            .filter(Column::GuildId.eq(reading.guild_id))
            .order_by_desc(Column::DateKey)
    };
    let lost = counted(
        reading,
        boost_event::Entity::find()
            .filter(boost_event::Column::GuildId.eq(reading.guild_id))
            .filter(boost_event::Column::Kind.eq("STOP"))
            .filter(boost_event::Column::CreatedAt.gte(reading.since)),
    );
    let (latest, week_ago, lost) = tokio::try_join!(
        latest().one(db),
        latest()
            .filter(Column::DateKey.lte(day_key(WINDOW_DAYS)))
            .one(db),
        lost,
    )?;
    let latest = latest.as_ref();
    Ok(Boosts {
        has_data: latest.is_some(),
        tier: latest.map(|day| day.tier),
        boost_count: latest.map(|day| day.boost_count),
        booster_count: latest.map(|day| day.booster_count),
        // Nothing to compare to a week ago: no change is made up.
        delta: latest
            .zip(week_ago.as_ref())
            .map(|(day, before)| day.boost_count - before.boost_count),
        lost_recently: lost,
    })
}

/// The messages of a day: read, toxic, their toxicity in thousandths, read
/// for their emotion, then joyful, sad, angry and fearful.
type Tone = (
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Climate {
    enabled: bool,
    analyzed: i64,
    toxic_percent: Option<i64>,
    dominant_emotion: Option<&'static str>,
    history: Vec<i64>,
}

pub(super) async fn climate(reading: &Reading<'_>) -> Section<Climate> {
    use tone::{Column, Entity};
    let db = &reading.engine.db;
    let enabled = read_column::<aegis_config::Entity, bool>(
        db,
        aegis_config::Column::Enabled,
        (aegis_config::Column::GuildId, reading.data_id),
    );
    let days = Entity::find()
        .select_only()
        .column_as(Column::Analyzed.sum(), "analyzed_sum")
        .column_as(Column::Toxic.sum(), "toxic_sum")
        .column_as(Column::ToxicityMilli.sum(), "toxicity_sum")
        .column_as(Column::EmotionAnalyzed.sum(), "emotion_sum")
        .column_as(Column::Joy.sum(), "joy_sum")
        .column_as(Column::Sad.sum(), "sad_sum")
        .column_as(Column::Anger.sum(), "anger_sum")
        .column_as(Column::Fear.sum(), "fear_sum")
        .filter(Column::GuildId.eq(reading.guild_id))
        .filter(Column::DateKey.gte(day_key(WINDOW_DAYS - 1)))
        .group_by(Column::DateKey)
        .order_by_asc(Column::DateKey)
        .into_tuple::<Tone>()
        .all(db);
    let (enabled, days) = tokio::try_join!(enabled, days)?;

    let sum = |of: fn(&Tone) -> Option<i64>| days.iter().filter_map(of).sum::<i64>();
    let analyzed = sum(|day| day.0);
    let felt = sum(|day| day.3);
    let emotions = [
        ("fear", sum(|day| day.7)),
        ("anger", sum(|day| day.6)),
        ("sad", sum(|day| day.5)),
        ("joy", sum(|day| day.4)),
    ];
    // Between equals the last one is taken: joy before sadness.
    let dominant = emotions
        .iter()
        .max_by_key(|(_, messages)| *messages)
        .filter(|_| felt > 0)
        .map(|(name, _)| *name);
    // From 0 to 100, for the curve.
    let toxicity = |day: &Tone| match day.0 {
        Some(analyzed) if analyzed > 0 => {
            let average = day.2.unwrap_or(0) as f64 / analyzed as f64;
            (average / 10.0).round() as i64
        }
        _ => 0,
    };
    Ok(Climate {
        enabled: enabled.unwrap_or(false),
        analyzed,
        toxic_percent: percent(sum(|day| day.1), analyzed),
        dominant_emotion: dominant,
        history: days.iter().map(toxicity).collect(),
    })
}
