//! What the card offers: titles, backgrounds, fonts and emojis.
use std::collections::HashSet;

use runique::prelude::{
    serde_json::{self, Value as Json},
    *,
};

use super::{
    achievement,
    drawing::{Drawing, label_text},
};
use crate::saved::Earned;
use guild_core::user::rank_card::catalogue::{
    Achievement, BACKGROUNDS, BAR_STYLES, Decor, EMOJIS, FONTS, FRAMES, MAX_BADGES, MAX_EMOJIS,
    PATTERNS, USUAL_BACKGROUND, USUAL_BAR_STYLE, USUAL_FONT, USUAL_FRAME, USUAL_PATTERN,
};
use pages_core::dashboard::shared::writing::translated_texts::{number, text_with};

#[derive(Serialize)]
pub(super) struct TitleChoice {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) drawing: Drawing,
    pub(super) is_picked: bool,
}

#[derive(Serialize)]
pub(super) struct BackgroundChoice {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) swatch: String,
    pub(super) accent: String,
    pub(super) is_locked: bool,
    pub(super) lock_reason: String,
    pub(super) is_picked: bool,
}

#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) is_locked: bool,
    pub(super) lock_reason: String,
    pub(super) is_picked: bool,
}

#[derive(Serialize)]
pub(super) struct FontChoice {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) is_picked: bool,
}

#[derive(Serialize)]
pub(super) struct EmojiChoice {
    pub(super) value: &'static str,
    pub(super) image: &'static str,
    pub(super) is_picked: bool,
}

/// The card as the API reads and answers it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Picked {
    pub(super) background_id: String,
    pub(super) font_id: String,
    pub(super) emojis: Vec<String>,
    pub(super) frame_id: String,
    pub(super) pattern_id: String,
    pub(super) bar_style_id: String,
    pub(super) title_id: Option<String>,
    pub(super) badges: Vec<String>,
}

impl Picked {
    pub(super) fn usual() -> Self {
        Self {
            background_id: USUAL_BACKGROUND.to_string(),
            font_id: USUAL_FONT.to_string(),
            emojis: Vec::new(),
            frame_id: USUAL_FRAME.to_string(),
            pattern_id: USUAL_PATTERN.to_string(),
            bar_style_id: USUAL_BAR_STYLE.to_string(),
            title_id: None,
            badges: Vec::new(),
        }
    }

    /// What `saved` holds that the catalogue knows and the member earned, as
    /// `normalizeRankCardCustomization` keeps it.
    pub(super) fn kept(saved: &Json, earned: &HashSet<&str>) -> Self {
        let named = |field: &str| saved[field].as_str();
        let listed = |field: &str| {
            let items = saved[field]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            items.iter().filter_map(Json::as_str)
        };
        let is_earned = |id: &&str| achievement(id).is_some() && earned.contains(id);
        let open = |unlocked_by: Option<&str>| unlocked_by.is_none_or(|id| earned.contains(id));

        let background = BACKGROUNDS
            .iter()
            .find(|preset| Some(preset.id) == named("backgroundId") && open(preset.unlocked_by));
        let decor = |presets: &[Decor], field: &str, usual: &str| {
            let preset = presets
                .iter()
                .find(|preset| Some(preset.id) == named(field) && open(preset.unlocked_by));
            preset.map_or(usual, |preset| preset.id).to_string()
        };
        let font = FONTS.iter().find(|font| Some(font.id) == named("fontId"));

        let mut emojis: Vec<String> = Vec::new();
        for emoji in listed("emojis") {
            let is_known = EMOJIS.iter().any(|(value, _)| *value == emoji);
            if is_known && !emojis.iter().any(|kept| kept == emoji) && emojis.len() < MAX_EMOJIS {
                emojis.push(emoji.to_string());
            }
        }
        let mut badges: Vec<String> = Vec::new();
        for badge in listed("badges").filter(is_earned) {
            if !badges.iter().any(|kept| kept == badge) && badges.len() < MAX_BADGES {
                badges.push(badge.to_string());
            }
        }

        Self {
            background_id: background
                .map_or(USUAL_BACKGROUND, |preset| preset.id)
                .to_string(),
            font_id: font.map_or(USUAL_FONT, |font| font.id).to_string(),
            emojis,
            frame_id: decor(FRAMES, "frameId", USUAL_FRAME),
            pattern_id: decor(PATTERNS, "patternId", USUAL_PATTERN),
            bar_style_id: decor(BAR_STYLES, "barStyleId", USUAL_BAR_STYLE),
            title_id: named("titleId").filter(is_earned).map(str::to_string),
            badges,
        }
    }

    pub(super) fn written(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// `120 / 500`; nothing for what is earned at once.
pub(super) fn progress(achievement: &Achievement, state: &Earned) -> Option<String> {
    if achievement.threshold <= 1.0 {
        return None;
    }
    let reached = state
        .metrics
        .get(achievement.metric)
        .copied()
        .unwrap_or(0.0);
    let reached = reached.min(achievement.threshold);
    Some(format!(
        "{} / {}",
        number(reached as i64),
        number(achievement.threshold as i64)
    ))
}

/// Which achievement opens a choice; nothing for one the catalogue lost.
pub(super) fn lock_reason(unlocked_by: Option<&str>) -> String {
    unlocked_by
        .and_then(achievement)
        .map(|achievement| text_with("rc_locked_by", &[("name", label_text(&achievement.label))]))
        .unwrap_or_default()
}

/// The gradient of a background, as the bot paints it; `computed_styles.js`
/// applies it.
pub(super) fn gradient(angle: &str, stops: &[(f64, &str)]) -> String {
    let stops: Vec<String> = stops
        .iter()
        .map(|(offset, color)| format!("{color} {}%", (offset * 100.0).round()))
        .collect();
    format!(
        "background: linear-gradient({angle}, {});",
        stops.join(", ")
    )
}
