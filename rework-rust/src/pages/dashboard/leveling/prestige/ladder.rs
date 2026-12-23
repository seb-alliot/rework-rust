//! The ladder of tiers, drawn by a curve, and what an absence costs.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    answer::{Overview, Tier},
    ladder_curve::{
        BASE_RPS, Curve, EXPONENTS, FAMILIES, PACE_STEPS, STEEPNESS_STEPS, TIER_COUNTS, USUAL,
    },
    steps::{Slider, percent, step_of},
    tier_roles::{self, TierRoles},
};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    translated_texts::{Texts, text, texts},
};

/// The notches of the decay: days of absence forgiven, points lost a day, share
/// of the points lost a day, in percent.
const DECAY_STEPS: [(i64, i64, i64); 5] =
    [(14, 10, 0), (7, 20, 0), (3, 25, 0), (2, 40, 1), (1, 60, 2)];
/// Messages a day of a member who writes little, regularly, a lot.
const ACTIVITIES: [(&str, &str); 3] = [
    ("10", "prg_estimate_activity_low"),
    ("30", "prg_estimate_activity_mid"),
    ("100", "prg_estimate_activity_high"),
];
const USUAL_ACTIVITY: &str = "30";

/// What `ladder.js` says as the curve changes.
const DRAWN: &[&str] = &[
    "prg_ladder_count_value",
    "prg_ladder_legend_saved",
    "prg_ladder_impact",
    "prg_ladder_warning",
    "prg_estimate_under_a_day",
    "prg_estimate_days",
    "prg_estimate_months",
    "prg_estimate_years",
    "prg_decay_preview_bar",
    "prg_decay_preview_demotion",
    "prg_decay_preview_safe",
    "prg_decay_preview_desc",
    "prg_decay_preview",
    "prg_decay_lost_value",
    "prg_decay_share_value",
    "prg_streak_days",
    "prg_load_error",
];

#[derive(Serialize)]
pub struct LadderTab {
    saved: Value,
    tier_count: i64,
    tier_counts: (i64, i64),
    base_rp: i64,
    base_rps: (i64, i64),
    exponent: String,
    exponent_step: &'static str,
    exponents: (f64, f64),
    divisions: i64,
    pace: Slider,
    steepness: Slider,
    /// The fields of the usual curve.
    usual: Value,
    /// The ladder was set tier by tier: the sliders don't describe it.
    is_off_curve: bool,
    activities: Vec<Activity>,
    activity: &'static str,
    drawn: Drawn,
    roles: TierRoles,
    decay: Decay,
}

#[derive(Serialize)]
struct Activity {
    value: &'static str,
    label: String,
}

/// What `ladder.js` draws the ladder from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Drawn {
    /// The ladder the bot applies.
    ladder: Vec<Tier>,
    families: Vec<Value>,
    /// The saved gains, which say how long a tier takes.
    rp_per_xp: f64,
    reaction_rp: i64,
    reaction_daily_cap: i64,
    daily_rp_cap: i64,
    text: Texts,
}

#[derive(Serialize)]
struct Decay {
    is_on: bool,
    grace_days: i64,
    rp_per_day: i64,
    /// In percent.
    share: i64,
    floor: String,
    tiers: Vec<Tier>,
    slider: Slider,
}

pub fn load(overview: &Overview, roles: Option<&[Choice]>) -> LadderTab {
    let Overview { config, ladder, .. } = overview;
    let curve = Curve::of(config);
    LadderTab {
        saved: config.saved(),
        tier_count: curve.tier_count,
        tier_counts: TIER_COUNTS,
        base_rp: curve.base_rp,
        base_rps: BASE_RPS,
        exponent: curve.exponent.to_string(),
        exponent_step: step_of(curve.exponent, "0.05"),
        exponents: EXPONENTS,
        divisions: curve.divisions,
        pace: Slider::new(
            PACE_STEPS
                .iter()
                .map(|base| json!({ "ladderBaseRp": base }))
                .collect(),
            [
                "prg_ladder_pace_1",
                "prg_ladder_pace_2",
                "prg_ladder_pace_3",
                "prg_ladder_pace_4",
                "prg_ladder_pace_5",
            ],
        ),
        steepness: Slider::new(
            STEEPNESS_STEPS
                .iter()
                .map(|exponent| json!({ "ladderExponent": exponent }))
                .collect(),
            [
                "prg_ladder_steep_1",
                "prg_ladder_steep_2",
                "prg_ladder_steep_3",
                "prg_ladder_steep_4",
                "prg_ladder_steep_5",
            ],
        ),
        usual: json!({
            "ladderTierCount": USUAL.tier_count,
            "ladderBaseRp": USUAL.base_rp,
            "ladderExponent": USUAL.exponent,
            "ladderDivisions": USUAL.divisions,
        }),
        is_off_curve: !ladder.is_empty() && !curve.draws(ladder),
        activities: ACTIVITIES
            .into_iter()
            .map(|(value, label)| Activity {
                value,
                label: text(label),
            })
            .collect(),
        activity: USUAL_ACTIVITY,
        drawn: Drawn {
            ladder: ladder.clone(),
            families: FAMILIES
                .iter()
                .map(|(key, name, color)| json!({ "tier": key, "label": name, "color": color }))
                .collect(),
            rp_per_xp: config.rp_per_xp,
            reaction_rp: config.reaction_rp,
            reaction_daily_cap: config.reaction_daily_cap,
            daily_rp_cap: config.daily_rp_cap,
            text: texts(DRAWN),
        },
        roles: tier_roles::load(overview, roles),
        decay: Decay {
            is_on: config.decay_enabled,
            grace_days: config.decay_grace_days,
            rp_per_day: config.decay_rp_per_day,
            share: percent(config.decay_percent_per_day),
            floor: config.decay_floor_tier_key.clone().unwrap_or_default(),
            tiers: ladder.clone(),
            slider: Slider::new(
                DECAY_STEPS
                    .iter()
                    .map(|(grace, lost, share)| {
                        json!({
                            "decayGraceDays": grace,
                            "decayRpPerDay": lost,
                            "decayPercentPerDay": share,
                        })
                    })
                    .collect(),
                [
                    "prg_decay_level_1",
                    "prg_decay_level_2",
                    "prg_decay_level_3",
                    "prg_decay_level_4",
                    "prg_decay_level_5",
                ],
            ),
        },
    }
}
