//! The levels of a server and what each of them opens.
use runique::prelude::*;

use super::bot_answers::Answer;
use server_analytics_frame::drawing::chart_card::written_number;
use tools::writing::translated_texts::{text, text_with};

/// The boosts each level of a server asks, as Discord sets them.
const TIER_THRESHOLDS: [f64; 4] = [0.0, 2.0, 7.0, 14.0];

/// The boosts a Nitro subscription holds.
const BOOSTS_PER_NITRO: f64 = 2.0;

/// What each level unlocks.
const PERKS: [(&str, u8, &str); 19] = [
    ("emoji_100", 1, "boost_perk_emoji_100"),
    ("stickers_15", 1, "boost_perk_stickers_15"),
    ("audio_128", 1, "boost_perk_audio_128"),
    ("stream_720", 1, "boost_perk_stream_720"),
    ("animated_icon", 1, "boost_perk_animated_icon"),
    ("invite_background", 1, "boost_perk_invite_background"),
    ("emoji_150", 2, "boost_perk_emoji_150"),
    ("stickers_30", 2, "boost_perk_stickers_30"),
    ("audio_256", 2, "boost_perk_audio_256"),
    ("stream_1080", 2, "boost_perk_stream_1080"),
    ("banner", 2, "boost_perk_banner"),
    ("upload_50", 2, "boost_perk_upload_50"),
    ("role_icons", 2, "boost_perk_role_icons"),
    ("emoji_250", 3, "boost_perk_emoji_250"),
    ("stickers_60", 3, "boost_perk_stickers_60"),
    ("audio_384", 3, "boost_perk_audio_384"),
    ("vanity_url", 3, "boost_perk_vanity_url"),
    ("animated_banner", 3, "boost_perk_animated_banner"),
    ("upload_100", 3, "boost_perk_upload_100"),
];

#[derive(Serialize)]
pub(super) struct Tier {
    tier: u8,
    needs: f64,
    legend: String,
    reached: bool,
    perks: Vec<Perk>,
}

#[derive(Serialize)]
struct Perk {
    id: &'static str,
    label: String,
}

/// The level `boosts` boosts reach.
fn reached_tier(boosts: f64) -> usize {
    (1..=3)
        .rev()
        .find(|tier| boosts >= TIER_THRESHOLDS[*tier])
        .unwrap_or(0)
}

/// The boosts still needed for `tier`.
fn missing_boosts(boosts: f64, tier: usize) -> f64 {
    (TIER_THRESHOLDS[tier.min(3)] - boosts.max(0.0)).max(0.0)
}

/// What is missing for the next level.
pub(super) fn next_level(answer: &Answer, tier: usize) -> String {
    if tier < 3 {
        let missing = missing_boosts(answer.boost_count, tier + 1);
        text_with(
            "boost_calc_next",
            &[
                ("tier", &(tier + 1).to_string()),
                ("boosts", &written_number(missing)),
                (
                    "people",
                    &written_number((missing / BOOSTS_PER_NITRO).ceil()),
                ),
            ],
        )
    } else {
        text("boost_calc_max")
    }
}

/// How many boosts may stop before a level is lost.
pub(super) fn margin(answer: &Answer, tier: usize) -> String {
    match reached_tier(answer.boost_count) {
        0 => String::new(),
        reached => text_with(
            "boost_margin",
            &[
                (
                    "count",
                    &written_number(answer.boost_count - TIER_THRESHOLDS[reached]),
                ),
                ("tier", &(tier as i64 - 1).to_string()),
            ],
        ),
    }
}

pub(super) fn tiers_shown(tier: usize) -> Vec<Tier> {
    (1..=3u8)
        .map(|level| Tier {
            tier: level,
            needs: TIER_THRESHOLDS[level as usize],
            legend: format!(
                "{} · {}",
                text_with("boost_tier_label", &[("tier", &level.to_string())]),
                text_with(
                    "boost_tier_needs",
                    &[("boosts", &TIER_THRESHOLDS[level as usize].to_string())]
                ),
            ),
            reached: tier >= level as usize,
            perks: PERKS
                .iter()
                .filter(|(_, perk_tier, _)| *perk_tier == level)
                .map(|(id, _, label)| Perk {
                    id,
                    label: text(label),
                })
                .collect(),
        })
        .collect()
}
