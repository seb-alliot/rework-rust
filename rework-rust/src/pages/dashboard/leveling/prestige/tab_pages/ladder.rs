//! The ladder of tiers, drawn by a curve, and what an absence costs.
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*};

use super::tier_roles::{self, TierRoles};
use crate::{
    answer::{Overview, Tier},
    ladder_curve::{Curve, EXPONENTS, FAMILIES, PACE_STEPS, STEEPNESS_STEPS, TIER_COUNTS, USUAL},
    steps::step_of,
};
use guild_prestige::formulaires::RankingSettings;
use tools::{
    forms::{form_choices::Choice, shown_choices::Slider},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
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
    "prg_decay_lost_value",
    "prg_decay_share_value",
    "prg_streak_days",
];

#[derive(Serialize)]
pub struct LadderTab<'a> {
    form: RankingSettings,
    tier_counts: (i64, i64),
    exponent_step: &'static str,
    exponents: (f64, f64),
    pace: Slider,
    steepness: Slider,
    /// The fields of the usual curve.
    usual: CurveFields,
    /// The ladder was set tier by tier: the sliders don't describe it.
    is_off_curve: bool,
    activities: Vec<Activity>,
    activity: &'static str,
    drawn: Drawn<'a>,
    roles: TierRoles<'a>,
    decay: Decay<'a>,
}

#[derive(Serialize)]
struct Activity {
    value: &'static str,
    label: String,
}

/// What `ladder.js` draws the ladder from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Drawn<'a> {
    /// The ladder the bot applies, and the curve saved with it.
    ladder: &'a [Tier],
    curve: CurveFields,
    families: Vec<Family>,
    /// The saved gains, which say how long a tier takes.
    rp_per_xp: f64,
    reaction_rp: i64,
    reaction_daily_cap: i64,
    daily_rp_cap: i64,
    text: &'static Texts,
}

/// A curve, under the names of the fields that set it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurveFields {
    ladder_tier_count: i64,
    ladder_base_rp: i64,
    ladder_exponent: f64,
    ladder_divisions: i64,
}

impl CurveFields {
    fn of(curve: &Curve) -> Self {
        Self {
            ladder_tier_count: curve.tier_count,
            ladder_base_rp: curve.base_rp,
            ladder_exponent: curve.exponent,
            ladder_divisions: curve.divisions,
        }
    }
}

#[derive(Serialize)]
struct Family {
    tier: &'static str,
    label: &'static str,
    color: &'static str,
}

#[derive(Serialize)]
struct Decay<'a> {
    tiers: &'a [Tier],
    slider: Slider,
}

/// `sent`: what was refused.
pub fn load<'a>(
    overview: &'a Overview,
    roles: Option<&'a [Choice]>,
    request: &Page,
    sent: Option<RankingSettings>,
) -> LadderTab<'a> {
    let Overview { config, ladder, .. } = overview;
    let curve = Curve::of(config);
    LadderTab {
        form: sent.unwrap_or_else(|| config.form(request, &RankingSettings::LADDER)),
        tier_counts: TIER_COUNTS,
        exponent_step: step_of(curve.exponent, "0.05"),
        exponents: EXPONENTS,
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
        usual: CurveFields::of(&USUAL),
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
            ladder,
            curve: CurveFields::of(&curve),
            families: FAMILIES
                .iter()
                .map(|(tier, label, color)| Family { tier, label, color })
                .collect(),
            rp_per_xp: config.rp_per_xp,
            reaction_rp: config.reaction_rp,
            reaction_daily_cap: config.reaction_daily_cap,
            daily_rp_cap: config.daily_rp_cap,
            text: kept_texts(DRAWN),
        },
        roles: tier_roles::load(overview, roles, request),
        decay: Decay {
            tiers: ladder,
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
