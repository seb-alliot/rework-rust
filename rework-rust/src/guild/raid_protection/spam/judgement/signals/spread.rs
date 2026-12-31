//! The same thing sent again and again, or everywhere.
use runique::prelude::HashSet;

use super::{Kind, Searched, Signal};
use crate::spam::judgement::normal_form::is_only_a_gif;
use base_writing::sent_values::length;

/// From one channel to another, the text hardly changes.
const SAME_ELSEWHERE: f64 = 0.9;
/// In UTF-16 units.
const REPEATED_FROM: usize = 6;

/// The same message in several channels within seconds: a stolen account goes through all
/// those it can write in.
pub(super) fn cross_channel_burst(searched: &Searched<'_>) -> Option<Signal> {
    let (settings, message) = (searched.judged.settings, searched.judged.message);
    if !settings.cross_channel_enabled || message.normal_form.is_empty() {
        return None;
    }
    let same = searched
        .lately
        .iter()
        .filter(|(_, likeness)| *likeness >= SAME_ELSEWHERE);
    let mut channels: HashSet<&str> = same.map(|(sent, _)| sent.channel_id.as_str()).collect();
    channels.insert(&message.channel_id);
    let count = channels.len();
    let above = count as i64 - i64::from(settings.cross_channel_threshold);
    if above < 0 {
        return None;
    }
    let score = Ord::min(75, 55 + above * 10) as i32;
    Some(searched.detailed(
        Kind::CrossChannelBurst,
        score,
        &[("count", &count), ("seconds", &settings.window_seconds)],
    ))
}

pub(super) fn near_duplicate(searched: &Searched<'_>) -> Option<Signal> {
    let (settings, message) = (searched.judged.settings, searched.judged.message);
    if !settings.duplicate_enabled
        || length(&message.normal_form) < REPEATED_FROM
        || is_only_a_gif(searched.judged.content)
    {
        return None;
    }
    let (mut same, mut close) = (0, 0);
    for (sent, likeness) in &searched.lately {
        if sent.normal_form == message.normal_form {
            same += 1;
        } else if *likeness >= settings.duplicate_similarity {
            close += 1;
        }
    }
    let total = same + close;
    if total < 2 {
        return None;
    }
    let (kind, score) = if close == 0 {
        (Kind::RepeatIdentical, Ord::min(55, 28 + same * 9))
    } else {
        (Kind::NearDuplicate, Ord::min(50, 26 + total * 8))
    };
    let count = total + 1;
    Some(searched.detailed(
        kind,
        score,
        &[("count", &count), ("seconds", &settings.window_seconds)],
    ))
}

/// Files in a row, as when pictures of a scam are sent around.
pub(super) fn attachment_flood(searched: &Searched<'_>) -> Option<Signal> {
    let before = searched.lately.iter().filter(|(sent, _)| sent.has_file);
    let before = before.count();
    if !searched.judged.message.has_file || before < 2 {
        return None;
    }
    let count = before + 1;
    let seconds = searched.judged.settings.window_seconds;
    // At most the few messages remembered.
    let score = Ord::min(45, 22 + before * 8) as i32;
    Some(searched.detailed(
        Kind::AttachmentFlood,
        score,
        &[("count", &count), ("seconds", &seconds)],
    ))
}
