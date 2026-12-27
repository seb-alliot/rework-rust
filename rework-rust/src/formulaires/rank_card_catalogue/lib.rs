//! The catalogue of the rank card, as `packages/shared/src/rankCard` holds it:
//! what the bot draws from the same names. The profile's page shows it, and
//! the routes of the card keep a member to what it holds.
mod achievements;
mod backgrounds;
mod icons;
mod looks;

pub use achievements::ACHIEVEMENTS;
pub use backgrounds::BACKGROUNDS;
pub use looks::{BAR_STYLES, EMOJIS, FONTS, FRAMES, PATTERNS};

/// A name in the two languages of the dashboard.
pub struct Label {
    pub fr: &'static str,
    pub en: &'static str,
}

pub struct Achievement {
    pub id: &'static str,
    pub label: Label,
    pub description: Label,
    /// As the card writes it under the member's name.
    pub title: Label,
    pub tier: &'static str,
    /// The path of its badge, drawn in the colors of its tier.
    pub icon: &'static str,
    /// Its picture in `/rank-badges`, instead of the path.
    pub image: Option<&'static str>,
    /// What it counts; `manual` for those the Kotbo team gives.
    pub metric: &'static str,
    pub threshold: f64,
    /// Held only while its measure says so, and never written down.
    pub revocable: bool,
}

pub struct Background {
    pub id: &'static str,
    pub label: Label,
    pub gradient: &'static [(f64, &'static str)],
    pub accent_bar: &'static [(f64, &'static str)],
    /// The achievement that opens it.
    pub unlocked_by: Option<&'static str>,
}

/// A frame, a pattern or a style of the progress bar.
pub struct Decor {
    pub id: &'static str,
    pub label: Label,
    pub unlocked_by: Option<&'static str>,
}

pub struct Font {
    pub id: &'static str,
    pub label: Label,
}

pub const MAX_BADGES: usize = 3;

pub const MAX_EMOJIS: usize = 3;

pub const MANUAL: &str = "manual";

pub const USUAL_BACKGROUND: &str = "default";

pub const USUAL_FONT: &str = "default";

pub const USUAL_FRAME: &str = "classic";

pub const USUAL_PATTERN: &str = "none";

pub const USUAL_BAR_STYLE: &str = "solid";

/// The colors of a badge, from its top left to its bottom right.
pub const TIERS: &[(&str, &[&str])] = &[
    ("bronze", &["#f0b27a", "#a0522d"]),
    ("silver", &["#f1f5f9", "#94a3b8"]),
    ("gold", &["#fde68a", "#d97706"]),
    ("legendary", &["#c4b5fd", "#f472b6", "#22d3ee"]),
    ("kotbo", &["#67e8f9", "#22d3ee", "#0369a1"]),
];
