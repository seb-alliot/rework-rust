//! Messages no hand could have typed.
use super::{Kind, Searched, Signal};
use base_writing::sent_values::length;

/// In UTF-16 units: a shorter message may leave before Discord tells of the typing.
const TYPED_FROM: usize = 40;
/// Discord shows somebody typing for ten seconds: this leaves room.
const TYPING_LASTS_SECONDS: i64 = 60;
/// Below, a message pasted looks like one typed fast.
const PASTED_FROM: usize = 200;
/// In letters by second: 180 words a minute, above the best typists.
const FASTEST_TYPIST: f64 = 15.0;
/// The text came at once.
const SURELY_PASTED: f64 = 50.0;
const BURST_MILLISECONDS: i64 = 3000;
/// The spread of the intervals by their mean: a human is far above 0.35.
const MOST_REGULAR: f64 = 0.15;

/// A long message sent without a trace of typing: scripts don't care to fake it.
pub(super) fn no_typing(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let written = length(judged.content);
    if !judged.settings.typing_signal_enabled
        || !judged.before.is_typing_told
        || written < TYPED_FROM
        || has_just_typed(searched)
    {
        return None;
    }
    Some(searched.detailed(
        Kind::NoTyping,
        40,
        &[("length", &written), ("seconds", &TYPING_LASTS_SECONDS)],
    ))
}

fn has_just_typed(searched: &Searched<'_>) -> bool {
    let (judged, now) = (searched.judged, searched.judged.message.at);
    let last = judged.before.last_typing_at;
    last.is_some_and(|last| now - last <= TYPING_LASTS_SECONDS * 1000)
}

/// A long message that came after far too little typing. Pasting is no fault by itself: it
/// scores low, and code isn't counted.
pub(super) fn paste_burst(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let written = length(judged.content);
    if !judged.settings.paste_signal_enabled
        || !judged.before.is_typing_told
        || written < PASTED_FROM
        || judged.content.contains("```")
        || !has_just_typed(searched)
    {
        return None;
    }
    let typed_for = Ord::max(judged.message.at - judged.before.typing_since?, 0);
    let seconds = typed_for as f64 / 1000.0;
    let speed = written as f64 / seconds.max(1.0);
    if speed <= FASTEST_TYPIST {
        return None;
    }
    let score = if speed >= SURELY_PASTED { 35 } else { 25 };
    let (seconds, rate) = (tenths(typed_for), speed.round());
    Some(searched.detailed(
        Kind::PasteBurst,
        score,
        &[("length", &written), ("seconds", &seconds), ("rate", &rate)],
    ))
}

/// Milliseconds in seconds, to the tenth. A half goes up, as in JavaScript: Rust would write
/// 0.2 for 250.
fn tenths(milliseconds: i64) -> String {
    let is_half = milliseconds % 500 == 250;
    let milliseconds = milliseconds + i64::from(is_half);
    format!("{:.1}", milliseconds as f64 / 1000.0)
}

pub(super) fn inhuman_rate(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    let since = judged.message.at - BURST_MILLISECONDS;
    let messages = judged.before.messages.iter();
    let recent = messages.filter(|message| message.at >= since).count();
    if !judged.settings.cadence_enabled || recent < 4 {
        return None;
    }
    let count = recent + 1;
    // Three each second.
    let score = if count >= 9 { 50 } else { 35 };
    Some(searched.detailed(Kind::InhumanRate, score, &[("count", &count)]))
}

/// The same time between messages, however slow: a program, not a member.
pub(super) fn regular_intervals(searched: &Searched<'_>) -> Option<Signal> {
    let judged = searched.judged;
    if !judged.settings.cadence_enabled {
        return None;
    }
    let mut times: Vec<i64> = searched
        .lately
        .iter()
        .map(|(message, _)| message.at)
        .collect();
    times.push(judged.message.at);
    times.sort_unstable();
    if times.len() < 5 {
        return None;
    }
    let gaps: Vec<f64> = times
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) as f64)
        .collect();
    let count = gaps.len();
    let mean = gaps.iter().sum::<f64>() / count as f64;
    if mean == 0.0 {
        return None;
    }
    let squares = gaps.iter().map(|gap| (gap - mean).powi(2));
    let deviation = (squares.sum::<f64>() / count as f64).sqrt();
    if deviation / mean > MOST_REGULAR {
        return None;
    }
    let (deviation, mean) = (deviation.round(), mean.round());
    Some(searched.detailed(
        Kind::RegularIntervals,
        32,
        &[("count", &count), ("stdDev", &deviation), ("mean", &mean)],
    ))
}
