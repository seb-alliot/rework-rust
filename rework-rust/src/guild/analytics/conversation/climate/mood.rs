//! The mood read in the counters of AegisAI.
use std::ops::AddAssign;

use runique::prelude::*;
use sea_orm::IdenStatic;

use crate::{rounded, share};
use entities_protection::aegis_hourly_stat as stat;

/// The mood of a period or of a channel.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMood {
    #[serde(flatten)]
    pub toxicity: ShownToxicity,
    pub emotion_analyzed: i64,
    pub emotions: Emotions,
    pub dominant: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownToxicity {
    pub analyzed: i64,
    pub toxic: i64,
    pub severe: i64,
    pub toxic_rate: Option<f64>,
    pub avg_toxicity: Option<f64>,
}

/// How many messages show each one.
#[derive(Serialize)]
pub struct Emotions {
    pub anger: i64,
    pub fear: i64,
    pub joy: i64,
    pub neutral: i64,
    pub sad: i64,
    pub surprise: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodOfDay {
    pub date_key: String,
    #[serde(flatten)]
    pub toxicity: ShownToxicity,
    #[serde(flatten)]
    pub emotions: Emotions,
}

const EMOTIONS: [&str; 6] = ["joy", "sad", "anger", "fear", "surprise", "neutral"];

/// What the counters add up to for a day or a channel, in the order
/// `summed` asks for them.
pub(super) type Row = (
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
pub(super) struct Mood {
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
pub(super) fn average(toxicity: i64, analyzed: i64) -> Option<f64> {
    (analyzed > 0).then(|| rounded(toxicity as f64 / analyzed as f64) / 10.0)
}

impl Mood {
    pub(super) fn of(row: Row) -> (String, Self) {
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

    fn emotions(&self) -> Emotions {
        let [joy, sad, anger, fear, surprise, neutral] = self.emotions;
        Emotions {
            anger,
            fear,
            joy,
            neutral,
            sad,
            surprise,
        }
    }

    fn toxicity(&self) -> ShownToxicity {
        ShownToxicity {
            analyzed: self.analyzed,
            toxic: self.toxic,
            severe: self.severe,
            toxic_rate: share(self.toxic, self.analyzed),
            avg_toxicity: average(self.toxicity, self.analyzed),
        }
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

    pub(super) fn shown(&self) -> ShownMood {
        ShownMood {
            toxicity: self.toxicity(),
            emotion_analyzed: self.emotion_analyzed,
            emotions: self.emotions(),
            dominant: self.dominant(),
        }
    }

    pub(super) fn of_day(&self, day: String) -> MoodOfDay {
        MoodOfDay {
            date_key: day,
            toxicity: self.toxicity(),
            emotions: self.emotions(),
        }
    }
}

/// The counters from `start` to `end`, added up for each value of `by`.
pub(super) fn summed(
    guild_id: &str,
    by: stat::Column,
    start: &str,
    end: &str,
) -> Select<stat::Entity> {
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

pub(super) fn counted(guild_id: &str, start: &str, end: &str) -> Select<stat::Entity> {
    stat::Entity::find()
        .select_only()
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(stat::Column::DateKey.gte(start))
        .filter(stat::Column::DateKey.lte(end))
}
