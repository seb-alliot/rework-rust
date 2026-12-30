//! What a score calls for, and what several of them together tell: a channel where the
//! tone rises, a member harassed, another in distress. All of it is in memory: these
//! windows last minutes, and a restart starts them again.
// Bot: aegisSignals.ts.
use std::sync::{LazyLock, Mutex, PoisonError};

use runique::prelude::HashMap;

use super::{
    api::{Emotion, Felt},
    settings::Settings,
};

/// An anger this strong counts for the tone of the channel, even without an insult.
const STRONG_ANGER: f64 = 80.0;
const MOST_KEPT: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The bot acts alone.
    Act,
    /// The staff decides.
    Review,
    Nothing,
}

/// Above the threshold to act, the bot doesn't act alone on an exempted member, nor so late
/// that removing the message would lose the channel.
pub fn decision(toxicity: f64, settings: &Settings, is_held_back: bool) -> Decision {
    let points = toxicity * 100.0;
    if points >= f64::from(settings.auto_threshold) && !is_held_back {
        Decision::Act
    } else if points >= f64::from(Ord::min(settings.auto_threshold, settings.review_threshold)) {
        Decision::Review
    } else {
        Decision::Nothing
    }
}

pub fn is_toxic(toxicity: Option<f64>, settings: &Settings) -> bool {
    toxicity.is_some_and(|toxicity| toxicity * 100.0 >= f64::from(settings.review_threshold))
}

pub fn is_heated(toxicity: Option<f64>, felt: Option<Felt>, settings: &Settings) -> bool {
    let is_angry = |felt: Felt| felt.label == Emotion::Anger && felt.score * 100.0 >= STRONG_ANGER;
    is_toxic(toxicity, settings) || felt.is_some_and(is_angry)
}

/// Sadness or fear, very strong, in a message that isn't toxic itself: an insult often
/// comes out as sad.
pub fn is_distress(toxicity: Option<f64>, felt: Option<Felt>, settings: &Settings) -> bool {
    let is_strong = |felt: Felt| {
        matches!(felt.label, Emotion::Sad | Emotion::Fear)
            && felt.score * 100.0 >= f64::from(settings.distress_threshold)
    };
    felt.is_some_and(is_strong) && !is_toxic(toxicity, settings)
}

/// Makes room, the oldest first.
fn make_room<T>(kept: &mut HashMap<String, T>, last: impl Fn(&T) -> i64) {
    if kept.len() <= MOST_KEPT {
        return;
    }
    let mut times: Vec<i64> = kept.values().map(&last).collect();
    times.sort_unstable();
    let oldest_kept = times.get(kept.len() / 10).copied().unwrap_or(i64::MAX);
    kept.retain(|_, one| last(one) > oldest_kept);
}

/// The heated messages of a channel, or since when it is held for calm.
#[derive(Default)]
struct Tone {
    heated: Vec<(i64, String)>,
    calm_until: i64,
    last: i64,
}

static TONES: LazyLock<Mutex<HashMap<String, Tone>>> = LazyLock::new(Mutex::default);

/// Adds a heated message. Gives who wrote them, and how many they are, once enough of them
/// came from two members at least.
pub fn rising_tone(
    channel: String,
    author_id: &str,
    now: i64,
    settings: &Settings,
) -> Option<(Vec<String>, usize)> {
    let mut tones = TONES.lock().unwrap_or_else(PoisonError::into_inner);
    make_room(&mut tones, |tone| Ord::max(tone.last, tone.calm_until));
    let tone = tones.entry(channel).or_default();
    if tone.calm_until > now {
        return None;
    }
    let window = i64::from(settings.conflict_window_sec) * 1000;
    tone.last = now;
    tone.heated.retain(|(at, _)| now - at <= window);
    tone.heated.push((now, author_id.to_string()));
    let mut authors: Vec<String> = Vec::new();
    for (_, author) in &tone.heated {
        if !authors.contains(author) {
            authors.push(author.clone());
        }
    }
    let count = tone.heated.len();
    if !is_reached(count, settings.conflict_message_threshold) || authors.len() < 2 {
        return None;
    }
    tone.heated.clear();
    tone.calm_until = now + i64::from(settings.conflict_duration_min) * 60_000;
    Some((authors, count))
}

pub fn is_reached(count: usize, threshold: i32) -> bool {
    i64::try_from(count).unwrap_or(i64::MAX) >= i64::from(threshold)
}

static TARGETED: LazyLock<Mutex<HashMap<String, Vec<i64>>>> = LazyLock::new(Mutex::default);

/// Adds a toxic message of a member to another, named together by `pair`. Gives how many
/// there are once they are enough, and starts again from none.
pub fn repeated_targeting(pair: String, now: i64, settings: &Settings) -> Option<usize> {
    let mut targeted = TARGETED.lock().unwrap_or_else(PoisonError::into_inner);
    make_room(&mut targeted, |times| {
        times.last().copied().unwrap_or(i64::MIN)
    });
    let window = i64::from(settings.harassment_window_min) * 60_000;
    let times = targeted.entry(pair.clone()).or_default();
    times.retain(|at| now - at <= window);
    times.push(now);
    let count = times.len();
    if !is_reached(count, settings.harassment_threshold) {
        return None;
    }
    targeted.remove(&pair);
    Some(count)
}

static IN_DISTRESS: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Mutex::default);

/// One alert by member and by period: the staff isn't to be flooded.
pub fn may_tell_distress(member: String, now: i64, settings: &Settings) -> bool {
    let mut told = IN_DISTRESS.lock().unwrap_or_else(PoisonError::into_inner);
    let period = i64::from(settings.distress_cooldown_hours) * 3_600_000;
    if told.get(&member).is_some_and(|last| now - last < period) {
        return false;
    }
    make_room(&mut told, |last| *last);
    told.insert(member, now);
    true
}
