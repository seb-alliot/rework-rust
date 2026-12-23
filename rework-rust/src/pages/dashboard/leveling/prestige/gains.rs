//! What earns prestige points, and what a streak of active days adds.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    answer::Overview,
    ladder_curve::GAIN_STEPS,
    steps::{Slider, percent, step_of},
};
use crate::pages::dashboard::shared::translated_texts::{Texts, number, text, texts};

/// The notches of the streaks: bonus of a day and its ceiling, in percent, days
/// of absence forgiven, freezes given each week, freezes kept at most.
const STREAK_STEPS: [(i64, i64, i64, i64, i64); 5] = [
    (2, 20, 0, 0, 0),
    (3, 30, 1, 1, 1),
    (5, 50, 1, 1, 2),
    (8, 80, 2, 2, 3),
    (12, 120, 3, 2, 4),
];

/// What `gains.js` says as the settings change.
const DRAWN: &[&str] = &[
    "percent",
    "prg_streak_bonus_value",
    "prg_streak_days",
    "prg_streak_preview_bar",
    "prg_streak_preview_peak",
];

#[derive(Serialize)]
pub struct GainsTab {
    figures: Vec<Figure>,
    saved: Value,
    rp_per_xp: String,
    rp_step: &'static str,
    reaction_rp: i64,
    reaction_daily_cap: i64,
    daily_rp_cap: i64,
    gains: Slider,
    has_streaks: bool,
    /// In percent.
    streak_bonus: i64,
    streak_most: i64,
    streak_grace_days: i64,
    streak_weekly_freezes: i64,
    streak_max_freezes: i64,
    streaks: Slider,
    drawn: Texts,
}

#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
    icon: &'static str,
    tone: &'static str,
}

pub fn load(overview: &Overview) -> GainsTab {
    let Overview { config, stats, .. } = overview;
    GainsTab {
        figures: [
            ("prg_stat_ranked", stats.ranked_members, "users", "primary"),
            (
                "prg_stat_streaks",
                stats.active_streaks,
                "activity",
                "warning",
            ),
            ("prg_stat_total_rp", stats.total_rp, "bar-chart", "success"),
            ("prg_stat_best_streak", stats.best_streak, "crown", "pink"),
        ]
        .into_iter()
        .map(|(label, value, icon, tone)| Figure {
            label: text(label),
            value: number(value),
            icon,
            tone,
        })
        .collect(),
        saved: config.saved(),
        rp_per_xp: config.rp_per_xp.to_string(),
        rp_step: step_of(config.rp_per_xp, "0.05"),
        reaction_rp: config.reaction_rp,
        reaction_daily_cap: config.reaction_daily_cap,
        daily_rp_cap: config.daily_rp_cap,
        gains: Slider::new(
            GAIN_STEPS
                .iter()
                .map(|(by_xp, by_reaction, reactions, ceiling)| {
                    json!({
                        "rpPerXp": by_xp,
                        "reactionRp": by_reaction,
                        "reactionDailyCap": reactions,
                        "dailyRpCap": ceiling,
                    })
                })
                .collect(),
            [
                "prg_gains_level_1",
                "prg_gains_level_2",
                "prg_gains_level_3",
                "prg_gains_level_4",
                "prg_gains_level_5",
            ],
        ),
        has_streaks: config.streak_enabled,
        streak_bonus: percent(config.streak_bonus_per_day),
        streak_most: percent(config.streak_max_bonus),
        streak_grace_days: config.streak_grace_days,
        streak_weekly_freezes: config.streak_weekly_freezes,
        streak_max_freezes: config.streak_max_freezes,
        streaks: Slider::new(
            STREAK_STEPS
                .iter()
                .map(|(bonus, most, grace, weekly, kept)| {
                    json!({
                        "streakBonusPerDay": bonus,
                        "streakMaxBonus": most,
                        "streakGraceDays": grace,
                        "streakWeeklyFreezes": weekly,
                        "streakMaxFreezes": kept,
                    })
                })
                .collect(),
            [
                "prg_streak_level_1",
                "prg_streak_level_2",
                "prg_streak_level_3",
                "prg_streak_level_4",
                "prg_streak_level_5",
            ],
        ),
        drawn: texts(DRAWN),
    }
}
