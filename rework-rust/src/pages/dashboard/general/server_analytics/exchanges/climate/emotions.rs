//! What the exchanges feel like: the emotions day by day, and their mix.
use runique::prelude::*;

use super::{EMOTIONS, bot_answers::Day, page_parts::Mood, written_rate};
use crate::drawing::chart_card::{day_and_month, written_number};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Layer, stacked},
    writing::translated_texts::text,
};

pub(super) fn emotions_by_day(daily: &[Day]) -> Chart {
    let mood_of = |day: &Day, emotion: &str| match emotion {
        "joy" => day.joy,
        "surprise" => day.surprise,
        "sad" => day.sad,
        "fear" => day.fear,
        _ => day.anger,
    };
    stacked(
        daily
            .iter()
            .map(|day| day_and_month(&day.date_key))
            .collect(),
        EMOTIONS
            .iter()
            .filter(|(emotion, _)| *emotion != "neutral")
            .map(|(emotion, color)| Layer {
                label: emotion_label(emotion),
                color,
                values: daily.iter().map(|day| mood_of(day, emotion)).collect(),
            })
            .collect(),
        &written_number,
    )
}

pub(super) fn emotions_mix(emotions: &HashMap<String, f64>) -> Vec<Mood> {
    let felt = |emotion: &str| emotions.get(emotion).copied().unwrap_or_default();
    let whole: f64 = EMOTIONS.iter().map(|(emotion, _)| felt(emotion)).sum();
    EMOTIONS
        .iter()
        .map(|(emotion, color)| {
            let share = if whole > 0.0 {
                felt(emotion) / whole * 100.0
            } else {
                0.0
            };
            Mood {
                label: emotion_label(emotion),
                color,
                share,
                share_label: written_rate(share),
            }
        })
        .collect()
}

/// The name of an emotion the bot knows; a dash for another.
pub(super) fn emotion_label(emotion: &str) -> String {
    match emotion {
        "joy" => text("aegis_emotion_joy"),
        "sad" => text("aegis_emotion_sad"),
        "anger" => text("aegis_emotion_anger"),
        "fear" => text("aegis_emotion_fear"),
        "surprise" => text("aegis_emotion_surprise"),
        "neutral" => text("aegis_emotion_neutral"),
        _ => "—".to_string(),
    }
}
