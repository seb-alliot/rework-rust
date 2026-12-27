//! The climate of a member's messages as Aegis measured it: how toxic, and
//! which emotions. Everything is read from the daily counters, never from the
//! messages themselves.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::{day_key, rounded, to_tenth};
use base_database::db::now;
use base_writing::format::IsoDate;
use entities_protection::{aegis_detection as detection, aegis_member_daily_stat as daily};

/// The latest detections shown.
const DETECTIONS_SHOWN: u64 = 10;

/// What Aegis counted over some days.
#[derive(Clone, Copy, Default)]
struct Counted {
    analyzed: i64,
    toxic: i64,
    /// The toxicity of the analyzed messages, in thousandths, added up.
    toxicity_milli: i64,
    emotion_analyzed: i64,
    /// In the order Aegis lists them, `neutral` last.
    emotions: [i64; 6],
}

const EMOTIONS: [&str; 6] = ["joy", "sad", "anger", "fear", "surprise", "neutral"];
const NEUTRAL: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSummary {
    pub analyzed: i64,
    pub toxic: i64,
    pub severe: i32,
    pub toxic_rate: Option<f64>,
    pub avg_toxicity: Option<f64>,
    pub emotion_analyzed: i64,
    pub emotions: Emotions,
    pub dominant: Option<&'static str>,
}

/// How many messages carry each of [`EMOTIONS`].
#[derive(Serialize)]
pub struct Emotions {
    joy: i64,
    sad: i64,
    anger: i64,
    fear: i64,
    surprise: i64,
    neutral: i64,
}

impl Counted {
    fn of_day(day: &daily::Model) -> Self {
        Self {
            analyzed: day.analyzed.into(),
            toxic: day.toxic.into(),
            toxicity_milli: day.toxicity_milli.into(),
            emotion_analyzed: day.emotion_analyzed.into(),
            emotions: [
                day.joy,
                day.sad,
                day.anger,
                day.fear,
                day.surprise,
                day.neutral,
            ]
            .map(i64::from),
        }
    }

    fn add(&mut self, other: &Self) {
        self.analyzed += other.analyzed;
        self.toxic += other.toxic;
        self.toxicity_milli += other.toxicity_milli;
        self.emotion_analyzed += other.emotion_analyzed;
        for (emotion, more) in self.emotions.iter_mut().zip(other.emotions) {
            *emotion += more;
        }
    }

    /// From 0 to 100 with one decimal; nothing without an analyzed message.
    fn average_toxicity(&self) -> Option<f64> {
        (self.analyzed > 0)
            .then(|| rounded(self.toxicity_milli as f64 / self.analyzed as f64) / 10.0)
    }

    /// The share of toxic messages, in percent with one decimal.
    fn toxic_rate(&self) -> Option<f64> {
        (self.analyzed > 0).then(|| to_tenth(self.toxic as f64 / self.analyzed as f64 * 100.0))
    }

    /// The most frequent emotion besides the neutral one, which only wins
    /// alone.
    fn dominant_emotion(&self) -> Option<&'static str> {
        let mut dominant: Option<usize> = None;
        for emotion in 0..NEUTRAL {
            let count = self.emotions[emotion];
            if count > 0 && dominant.is_none_or(|best| count > self.emotions[best]) {
                dominant = Some(emotion);
            }
        }
        dominant
            .or((self.emotions[NEUTRAL] > 0).then_some(NEUTRAL))
            .map(|emotion| EMOTIONS[emotion])
    }

    fn summary(&self) -> ShownSummary {
        let [joy, sad, anger, fear, surprise, neutral] = self.emotions;
        ShownSummary {
            analyzed: self.analyzed,
            toxic: self.toxic,
            severe: 0,
            toxic_rate: self.toxic_rate(),
            avg_toxicity: self.average_toxicity(),
            emotion_analyzed: self.emotion_analyzed,
            emotions: Emotions {
                joy,
                sad,
                anger,
                fear,
                surprise,
                neutral,
            },
            dominant: self.dominant_emotion(),
        }
    }
}

/// What is read of a detection.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "detection::Entity")]
struct Detected {
    id: String,
    kind: String,
    source: String,
    status: String,
    action: String,
    toxicity: Option<f64>,
    emotion: Option<String>,
    channel_id: String,
    created_at: NaiveDateTime,
    excerpt: Option<String>,
}

#[derive(Serialize)]
pub struct ShownClimateOfMember {
    pub days: Vec<ClimateOfDay>,
    pub summary: ShownSummary,
    pub detections: Vec<ListedDetection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDetection {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub status: String,
    pub action: String,
    pub toxicity: Option<f64>,
    pub emotion: Option<String>,
    pub channel_id: String,
    pub created_at: IsoDate,
    pub excerpt: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClimateOfDay {
    pub date_key: String,
    pub analyzed: i64,
    pub toxic: i64,
    pub avg_toxicity: Option<f64>,
}

/// The member's climate over the last `days` days, today included. The
/// excerpts of their messages are left out unless `with_excerpts`.
pub async fn climate_of_member(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    days: i64,
    with_excerpts: bool,
) -> Result<ShownClimateOfMember, DbErr> {
    let end = now().date();
    let start = end - TimeDelta::days(days - 1);
    let counters = daily::Entity::find()
        .filter(daily::Column::GuildId.eq(guild_id))
        .filter(daily::Column::UserId.eq(user_id))
        .filter(daily::Column::DateKey.between(day_key(start), day_key(end)))
        .all(db);
    let detections = detection::Entity::find()
        .filter(detection::Column::GuildId.eq(guild_id))
        .filter(detection::Column::AuthorId.eq(user_id))
        .order_by_desc(detection::Column::CreatedAt)
        .limit(DETECTIONS_SHOWN)
        .into_partial_model::<Detected>()
        .all(db);
    let (counters, detections) = tokio::try_join!(counters, detections)?;

    let by_day: HashMap<&str, Counted> = counters
        .iter()
        .map(|day| (day.date_key.as_str(), Counted::of_day(day)))
        .collect();
    let mut total = Counted::default();
    let days: Vec<_> = start
        .iter_days()
        .take_while(|day| *day <= end)
        .map(|day| {
            let key = day_key(day);
            let counted = by_day.get(key.as_str()).copied().unwrap_or_default();
            total.add(&counted);
            ClimateOfDay {
                date_key: key,
                analyzed: counted.analyzed,
                toxic: counted.toxic,
                avg_toxicity: counted.average_toxicity(),
            }
        })
        .collect();

    let detections: Vec<_> = detections
        .into_iter()
        .map(|detection| ListedDetection {
            id: detection.id,
            kind: detection.kind,
            source: detection.source,
            status: detection.status,
            action: detection.action,
            toxicity: detection.toxicity,
            emotion: detection.emotion,
            channel_id: detection.channel_id,
            created_at: IsoDate(detection.created_at),
            excerpt: detection.excerpt.filter(|_| with_excerpts),
        })
        .collect();
    Ok(ShownClimateOfMember {
        days,
        summary: total.summary(),
        detections,
    })
}
