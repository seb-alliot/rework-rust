//! The levels of a server and what each of them opens.
use runique::prelude::*;

/// The boosts each level of a server asks, as Discord sets them.
pub(super) const TIER_THRESHOLDS: [f64; 4] = [0.0, 2.0, 7.0, 14.0];

/// What each level unlocks.
pub(super) const PERKS: [(&str, u8, &str); 19] = [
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
    pub(super) tier: u8,
    pub(super) needs: f64,
    pub(super) legend: String,
    pub(super) reached: bool,
    pub(super) perks: Vec<Perk>,
}

#[derive(Serialize)]
pub(super) struct Perk {
    pub(super) id: &'static str,
    pub(super) label: String,
}

/// The level `boosts` boosts reach.
pub(super) fn reached_tier(boosts: f64) -> usize {
    (1..=3)
        .rev()
        .find(|tier| boosts >= TIER_THRESHOLDS[*tier])
        .unwrap_or(0)
}

/// The boosts still needed for `tier`.
pub(super) fn missing_boosts(boosts: f64, tier: usize) -> f64 {
    (TIER_THRESHOLDS[tier.min(3)] - boosts.max(0.0)).max(0.0)
}
