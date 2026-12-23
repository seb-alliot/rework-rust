//! The rank card's tab, as `RankCardCustomizer.svelte`: what the member picked
//! for the card of `/rank`, among what their achievements open. The card is the
//! member's own, on every server.
use std::collections::HashSet;

use runique::prelude::serde_json::{self, Value as Json};
use runique::{prelude::*, translation::current_lang};

use super::saved::{Earned, RankCardAnswer};
use crate::{
    pages::dashboard::shared::translated_texts::{number, text, text_with},
    user::rank_card::catalogue::{
        ACHIEVEMENTS, Achievement, BACKGROUNDS, BAR_STYLES, Decor, EMOJIS, FONTS, FRAMES, Label,
        MANUAL, MAX_BADGES, MAX_EMOJIS, PATTERNS, TIERS, USUAL_BACKGROUND, USUAL_BAR_STYLE,
        USUAL_FONT, USUAL_FRAME, USUAL_PATTERN,
    },
};

const API: &str = "/api/user/rank-card";

/// What `components/profile/rank_card.html` shows; `rank_card.js` keeps the
/// choices until they are saved.
#[derive(Serialize)]
pub struct RankCard {
    /// The bot gave nothing: the usual card, nothing earned.
    is_unread: bool,
    /// The card as saved and the usual one, as the API takes them.
    saved: String,
    usual: String,
    saves: String,
    preview: String,
    tiers: Vec<Tier>,
    achievements: Vec<Badge>,
    earned_count: String,
    badges_hint: String,
    badge_limit: String,
    emoji_limit: String,
    most_badges: usize,
    most_emojis: usize,
    badges_count: usize,
    emojis_count: usize,
    has_title: bool,
    titles: Vec<TitleChoice>,
    backgrounds: Vec<BackgroundChoice>,
    frames: Vec<Choice>,
    patterns: Vec<Choice>,
    bar_styles: Vec<Choice>,
    fonts: Vec<FontChoice>,
    emojis: Vec<EmojiChoice>,
}

/// The gradient a badge of that tier is filled with.
#[derive(Serialize)]
pub(in crate::pages) struct Tier {
    name: &'static str,
    stops: Vec<Stop>,
}

#[derive(Serialize)]
struct Stop {
    offset: f64,
    color: &'static str,
}

#[derive(Serialize)]
struct Badge {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    drawing: Drawing,
    is_earned: bool,
    /// Shown on the card.
    is_picked: bool,
    /// How far the member is, or who gives it.
    note: Option<String>,
}

/// A badge: its picture, or its path in the colors of its tier.
#[derive(Serialize)]
pub(in crate::pages) struct Drawing {
    image: Option<&'static str>,
    path: &'static str,
    tier: &'static str,
}

#[derive(Serialize)]
struct TitleChoice {
    id: &'static str,
    label: &'static str,
    drawing: Drawing,
    is_picked: bool,
}

#[derive(Serialize)]
struct BackgroundChoice {
    id: &'static str,
    label: &'static str,
    swatch: String,
    accent: String,
    is_locked: bool,
    lock_reason: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct Choice {
    id: &'static str,
    label: &'static str,
    is_locked: bool,
    lock_reason: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct FontChoice {
    id: &'static str,
    label: &'static str,
    is_picked: bool,
}

#[derive(Serialize)]
struct EmojiChoice {
    value: &'static str,
    image: &'static str,
    is_picked: bool,
}

/// The card as the API reads and answers it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Picked {
    background_id: String,
    font_id: String,
    emojis: Vec<String>,
    frame_id: String,
    pattern_id: String,
    bar_style_id: String,
    title_id: Option<String>,
    badges: Vec<String>,
}

impl Picked {
    fn usual() -> Self {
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
    fn kept(saved: &Json, earned: &HashSet<&str>) -> Self {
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

    fn written(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

impl RankCard {
    pub fn of(answer: Option<RankCardAnswer>) -> Self {
        let is_unread = answer.is_none();
        let (saved, state) = answer.map_or_else(
            || (Json::Null, Earned::default()),
            |answer| (answer.customization, answer.achievements),
        );
        let earned: HashSet<&str> = state.unlocked.iter().map(|one| one.id.as_str()).collect();
        let picked = Picked::kept(&saved, &earned);
        let open = |unlocked_by: Option<&str>| unlocked_by.is_none_or(|id| earned.contains(id));
        let choices = |presets: &[Decor], picked: &str| -> Vec<Choice> {
            presets
                .iter()
                .map(|preset| Choice {
                    id: preset.id,
                    label: said(&preset.label),
                    is_locked: !open(preset.unlocked_by),
                    lock_reason: lock_reason(preset.unlocked_by),
                    is_picked: preset.id == picked,
                })
                .collect()
        };
        let earned_count = ACHIEVEMENTS
            .iter()
            .filter(|achievement| earned.contains(achievement.id))
            .count();
        let most = MAX_BADGES.to_string();

        Self {
            is_unread,
            saved: picked.written(),
            usual: Picked::usual().written(),
            saves: format!("PUT {API}"),
            preview: format!("{API}/preview"),
            tiers: tiers(),
            achievements: ACHIEVEMENTS
                .iter()
                .map(|achievement| {
                    let is_earned = earned.contains(achievement.id);
                    let by_staff = state
                        .unlocked
                        .iter()
                        .any(|one| one.id == achievement.id && one.granted_by_staff);
                    let reached = if !is_earned || by_staff {
                        progress(achievement, &state)
                    } else {
                        None
                    };
                    let is_given = !is_earned && achievement.metric == MANUAL;
                    Badge {
                        id: achievement.id,
                        label: said(&achievement.label),
                        description: said(&achievement.description),
                        drawing: drawing(achievement),
                        is_earned,
                        is_picked: picked.badges.iter().any(|badge| badge == achievement.id),
                        note: reached.or_else(|| is_given.then(|| text("rc_manual_hint"))),
                    }
                })
                .collect(),
            earned_count: text_with(
                "rc_unlocked_count",
                &[
                    ("count", &earned_count.to_string()),
                    ("total", &ACHIEVEMENTS.len().to_string()),
                ],
            ),
            badges_hint: text_with("rc_achievements_hint", &[("count", &most)]),
            badge_limit: text_with("rc_badge_limit", &[("count", &most)]),
            emoji_limit: text_with("rc_emoji_limit", &[("count", &MAX_EMOJIS.to_string())]),
            most_badges: MAX_BADGES,
            most_emojis: MAX_EMOJIS,
            badges_count: picked.badges.len(),
            emojis_count: picked.emojis.len(),
            has_title: picked.title_id.is_some(),
            titles: ACHIEVEMENTS
                .iter()
                .filter(|achievement| earned.contains(achievement.id))
                .map(|achievement| TitleChoice {
                    id: achievement.id,
                    label: said(&achievement.title),
                    drawing: drawing(achievement),
                    is_picked: picked.title_id.as_deref() == Some(achievement.id),
                })
                .collect(),
            backgrounds: BACKGROUNDS
                .iter()
                .map(|preset| BackgroundChoice {
                    id: preset.id,
                    label: said(&preset.label),
                    swatch: gradient("135deg", preset.gradient),
                    accent: gradient("90deg", preset.accent_bar),
                    is_locked: !open(preset.unlocked_by),
                    lock_reason: lock_reason(preset.unlocked_by),
                    is_picked: preset.id == picked.background_id,
                })
                .collect(),
            frames: choices(FRAMES, &picked.frame_id),
            patterns: choices(PATTERNS, &picked.pattern_id),
            bar_styles: choices(BAR_STYLES, &picked.bar_style_id),
            fonts: FONTS
                .iter()
                .map(|font| FontChoice {
                    id: font.id,
                    label: said(&font.label),
                    is_picked: font.id == picked.font_id,
                })
                .collect(),
            emojis: EMOJIS
                .iter()
                .map(|&(value, image)| EmojiChoice {
                    value,
                    image,
                    is_picked: picked.emojis.iter().any(|emoji| emoji == value),
                })
                .collect(),
        }
    }
}

fn achievement(id: &str) -> Option<&'static Achievement> {
    ACHIEVEMENTS.iter().find(|achievement| achievement.id == id)
}

/// What the drawings of the badges are filled with.
pub(in crate::pages) fn tiers() -> Vec<Tier> {
    let tier = |&(name, colors): &(&'static str, &'static [&'static str])| Tier {
        name,
        stops: colors
            .iter()
            .copied()
            .enumerate()
            .map(|(at, color)| Stop {
                offset: at as f64 / (colors.len().max(2) - 1) as f64,
                color,
            })
            .collect(),
    };
    TIERS.iter().map(tier).collect()
}

pub(in crate::pages) fn said(label: &Label) -> &'static str {
    if current_lang().code() == "fr" {
        label.fr
    } else {
        label.en
    }
}

pub(in crate::pages) fn drawing(achievement: &Achievement) -> Drawing {
    Drawing {
        image: achievement.image,
        path: achievement.icon,
        tier: achievement.tier,
    }
}

/// `120 / 500`; nothing for what is earned at once.
fn progress(achievement: &Achievement, state: &Earned) -> Option<String> {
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
fn lock_reason(unlocked_by: Option<&str>) -> String {
    unlocked_by
        .and_then(achievement)
        .map(|achievement| text_with("rc_locked_by", &[("name", said(&achievement.label))]))
        .unwrap_or_default()
}

/// The gradient of a background, as the bot paints it; `computed_styles.js`
/// applies it.
fn gradient(angle: &str, stops: &[(f64, &str)]) -> String {
    let stops: Vec<String> = stops
        .iter()
        .map(|(offset, color)| format!("{color} {}%", (offset * 100.0).round()))
        .collect();
    format!(
        "background: linear-gradient({angle}, {});",
        stops.join(", ")
    )
}
