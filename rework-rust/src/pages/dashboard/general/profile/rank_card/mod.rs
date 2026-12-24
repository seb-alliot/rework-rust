//! The rank card's tab, as `RankCardCustomizer.svelte`: what the member picked
//! for the card of `/rank`, among what their achievements open. The card is the
//! member's own, on every server.
mod choices;
mod drawing;

use std::collections::HashSet;

use runique::prelude::{serde_json::Value as Json, *};

use super::saved::{Earned, RankCardAnswer};
use choices::{
    BackgroundChoice, Choice, EmojiChoice, FontChoice, Picked, TitleChoice, gradient, lock_reason,
    progress,
};
use drawing::Badge;
use guild_core::user::rank_card::catalogue::{
    ACHIEVEMENTS, Achievement, BACKGROUNDS, BAR_STYLES, Decor, EMOJIS, FONTS, FRAMES, MANUAL,
    MAX_BADGES, MAX_EMOJIS, PATTERNS,
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

pub use drawing::{Drawing, Tier, drawing, label_text, tiers};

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
                    label: label_text(&preset.label),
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
                        label: label_text(&achievement.label),
                        description: label_text(&achievement.description),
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
                    label: label_text(&achievement.title),
                    drawing: drawing(achievement),
                    is_picked: picked.title_id.as_deref() == Some(achievement.id),
                })
                .collect(),
            backgrounds: BACKGROUNDS
                .iter()
                .map(|preset| BackgroundChoice {
                    id: preset.id,
                    label: label_text(&preset.label),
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
                    label: label_text(&font.label),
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
