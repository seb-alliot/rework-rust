//! Two accounts that write alike, at the same hours, never at the same minute.
// Bot: dc/pairwiseSignals.ts.
use runique::translation::Lang;

use super::{
    alike::{correlation, cosine, shared_part},
    habits::{Habits, Rhythm},
    signal,
};
use crate::double_accounts::evidence::signals::Signal;

pub(super) fn signals(lang: Lang, own: &Habits, other: &Habits) -> Vec<Signal> {
    let raise = |kind, score, words: &str, about: &[(&str, String)]| {
        let mut about = about.to_vec();
        about.push(("user", other.user_id.clone()));
        let words = format!("y5_pairwiseSignals_{words}");
        signal(lang, kind, score, &words, &other.user_id, &about)
    };
    // How alike they are, in percent and as it was worked out.
    let alike = |value: f64| {
        [
            ("pct", (value * 100.0).round().to_string()),
            ("value", format!("{value:.3}")),
        ]
    };
    let mut signals = Vec::new();

    let words = cosine(&own.words, &other.words);
    if words >= 0.9 {
        let score = (words - 0.9) * 10.0 * 50.0;
        signals.push(raise("stylometry_match", score, "style", &alike(words)));
    }

    let trigrams = shared_part(&own.trigrams, &other.trigrams);
    if trigrams >= 0.5 {
        let score = (trigrams - 0.5) * 2.0 * 35.0;
        signals.push(raise("ngram_match", score, "ngram", &alike(trigrams)));
    }

    let hours = correlation(&own.hours, &other.hours);
    if hours >= 0.7 {
        let score = (hours - 0.7) / 0.3 * 30.0;
        signals.push(raise("activity_heatmap", score, "heatmap", &alike(hours)));
    }

    let were_there_together = own.first_at <= other.last_at && other.first_at <= own.last_at;
    if were_there_together && let Some((together, least)) = never_together(own, other) {
        // The more they write, the less it is by chance.
        let score = 35.0 + (least / 50).min(15) as f64;
        let about = [
            ("collisions", together.to_string()),
            ("total", least.to_string()),
        ];
        signals.push(raise("temporal_exclusivity", score, "exclusive", &about));
    }

    let rhythms = RhythmLikeness::of(&own.rhythm, &other.rhythm);
    let rhythm = rhythms.average();
    if rhythm >= 0.85 {
        let about = [
            ("sim", format!("{:.0}", rhythm * 100.0)),
            ("length", format!("{:.2}", rhythms.length)),
            ("emoji", format!("{:.2}", rhythms.emojis)),
            ("caps", format!("{:.2}", rhythms.capitals)),
            ("punct", format!("{:.2}", rhythms.punctuation)),
        ];
        let score = (rhythm - 0.85) / 0.15 * 25.0;
        signals.push(raise("cadence_match", score, "cadence", &about));
    }

    let mentions = shared_part(&own.mentions, &other.mentions);
    if mentions >= 0.4 && own.mentions.intersection(&other.mentions).count() >= 3 {
        let score = mentions * 35.0;
        signals.push(raise("mention_network", score, "mention", &alike(mentions)));
    }

    let channels = own.channels.intersection(&other.channels).count();
    let have_talked =
        own.mentions.contains(&other.user_id) || other.mentions.contains(&own.user_id);
    if channels >= 2 && !have_talked && were_there_together {
        let about = [("count", channels.to_string())];
        signals.push(raise("never_interact", 20.0, "never", &about));
    }
    signals
}

/// For two accounts that both write a lot and almost never within the same minute: how
/// many minutes they share, out of those of the one that writes the least.
fn never_together(own: &Habits, other: &Habits) -> Option<(usize, usize)> {
    const FEWEST_MINUTES: usize = 40;
    const BY_CHANCE: f64 = 0.03;

    let least = own.minutes.len().min(other.minutes.len());
    if least < FEWEST_MINUTES {
        return None;
    }
    let together = own.minutes.intersection(&other.minutes).count();
    let is_rare = (together as f64 / least as f64) < BY_CHANCE;
    is_rare.then_some((together, least))
}

/// How alike each part of two rhythms is, from 0 to 1.
struct RhythmLikeness {
    length: f64,
    emojis: f64,
    capitals: f64,
    punctuation: f64,
}

impl RhythmLikeness {
    fn of(own: &Rhythm, other: &Rhythm) -> Self {
        let alike = |a: f64, b: f64, least: f64| {
            let apart = (a - b).abs() / a.max(b).max(least);
            1.0 - apart.min(1.0)
        };
        Self {
            length: alike(own.length, other.length, 1.0),
            emojis: alike(own.emojis, other.emojis, 0.01),
            capitals: alike(own.capitals, other.capitals, 0.01),
            punctuation: alike(own.punctuation, other.punctuation, 0.01),
        }
    }

    fn average(&self) -> f64 {
        (self.length + self.emojis + self.capitals + self.punctuation) / 4.0
    }
}
