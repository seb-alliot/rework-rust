//! What each level asks for, and the roles it gives.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    answer::{Answer, Clans, Config, RoleResync},
    level_curve::{EXPONENT_STEPS, LevelCurve, PACE_STEPS, USUAL},
    step_of,
    steps::{Slider, names},
};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice},
    member_visit::Visit,
    translated_texts::{Texts, text, text_with, texts},
};

/// What `progression.js` writes.
const DRAWN: &[&str] = &[
    "lv_curve_impact_many",
    "lv_curve_impact_many_lowered",
    "lv_curve_impact_none",
    "lv_curve_impact_one",
    "lv_curve_impact_one_lowered",
    "lv_curve_legend_saved",
    "lv_curve_milestone",
    "lv_curve_milestone_total",
    "lv_curve_population_bar",
    "lv_curve_population_beyond",
    "lv_estimate_days",
    "lv_estimate_months",
    "lv_estimate_under_a_day",
    "lv_estimate_years",
    "lv_reward_unreachable_hint",
    "lv_toast_resync_failed",
    "lv_toast_resynced",
    "lv_toast_resynced_one",
    "lv_unknown_role",
];

/// How many messages a day, and their texts.
const ACTIVITIES: [(&str, &str); 3] = [
    ("10", "lv_estimate_activity_low"),
    ("30", "lv_estimate_activity_mid"),
    ("100", "lv_estimate_activity_high"),
];
const USUAL_ACTIVITY: &str = "30";

/// The length of a common message, for the bonus of the long ones.
const COMMON_LENGTH: f64 = 100.0;

#[derive(Serialize)]
pub struct Progression {
    base_xp: i64,
    linear_xp: i64,
    exponent: String,
    exponent_step: &'static str,
    max_level: i64,
    pace: Slider,
    steepness: Slider,
    /// The fields of the usual curve.
    usual: Value,
    drawn: Drawn,
    activities: Vec<Activity>,
    activity: &'static str,
    resync: RoleResync,
    /// `None` when the bot doesn't answer.
    boost: Option<Boost>,
    stacks_rewards: bool,
    rewards: Vec<RewardRow>,
    roles: Vec<Choice>,
}

/// What `progression.js` draws the curve with.
#[derive(Serialize)]
struct Drawn {
    saved: LevelCurve,
    earns: Earned,
    roles: HashMap<String, String>,
    text: Texts,
}

/// What a member earns by message, to tell how long a level takes.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Earned {
    by_message: f64,
    most_messages: i64,
    daily_cap: i64,
}

#[derive(Serialize)]
struct Activity {
    value: &'static str,
    label: String,
}

/// The XP boost of the clan that won the season.
#[derive(Serialize)]
struct Boost {
    is_open: bool,
    is_on: bool,
    rate: String,
    rate_step: &'static str,
    winners: String,
}

#[derive(Serialize)]
struct RewardRow {
    id: String,
    level: i64,
    role: String,
    is_gone: bool,
}

pub async fn load(visit: &Visit, answer: &Answer) -> Progression {
    let config = &answer.config;
    let (roles, clans, resync) = tokio::join!(
        form_choices::roles(visit),
        visit.ask_bot::<Clans>("/clans"),
        visit.ask_bot::<RoleResync>("/leveling/role-resync"),
    );
    let known = roles.as_deref();
    let mut rewards: Vec<RewardRow> = answer
        .rewards
        .iter()
        .map(|reward| {
            let role = known.and_then(|roles| roles.iter().find(|role| role.id == reward.role_id));
            RewardRow {
                id: reward.id.clone(),
                level: reward.level,
                role: role.map_or_else(
                    || text_with("lv_unknown_role", &[("id", &reward.role_id)]),
                    |role| role.name.clone(),
                ),
                is_gone: known.is_some() && role.is_none(),
            }
        })
        .collect();
    rewards.sort_by_key(|reward| reward.level);
    let names_of_roles = known.unwrap_or_default().iter();
    Progression {
        base_xp: config.curve_base_xp,
        linear_xp: config.curve_linear_xp,
        exponent: config.curve_exponent.to_string(),
        exponent_step: step_of(config.curve_exponent),
        max_level: config.max_level,
        pace: Slider {
            steps: json!(PACE_STEPS),
            names: names("lv_curve_pace"),
        },
        steepness: Slider {
            steps: EXPONENT_STEPS
                .iter()
                .map(|exponent| json!({"curveExponent": exponent}))
                .collect(),
            names: names("lv_curve_steep"),
        },
        usual: json!({
            "curveBaseXp": USUAL.base_xp,
            "curveLinearXp": USUAL.linear_xp,
            "curveExponent": USUAL.exponent,
            "maxLevel": USUAL.max_level,
        }),
        drawn: Drawn {
            saved: config.curve(),
            earns: Earned::of(config),
            roles: names_of_roles
                .map(|role| (role.id.clone(), role.name.clone()))
                .collect(),
            text: texts(DRAWN),
        },
        activities: ACTIVITIES
            .iter()
            .map(|(value, label)| Activity {
                value,
                label: text(label),
            })
            .collect(),
        activity: USUAL_ACTIVITY,
        resync: resync.unwrap_or_default(),
        boost: clans.as_ref().map(|clans| Boost::of(clans, known)),
        stacks_rewards: config.stack_rewards,
        rewards,
        roles: roles.unwrap_or_default(),
    }
}

impl Earned {
    fn of(config: &Config) -> Self {
        let (longest, most) = (
            config.length_bonus_threshold as f64,
            config.length_bonus_max_multiplier,
        );
        let bonus = if config.length_bonus_enabled && longest > 0.0 && most > 1.0 {
            1.0 + (COMMON_LENGTH / longest).min(1.0) * (most - 1.0)
        } else {
            1.0
        };
        const SECONDS_PER_DAY: i64 = 86_400;
        Self {
            by_message: (config.xp_min + config.xp_max) as f64 / 2.0 * bonus,
            most_messages: SECONDS_PER_DAY / config.cooldown_seconds.max(1),
            daily_cap: config.daily_xp_cap,
        }
    }
}

impl Boost {
    fn of(clans: &Clans, roles: Option<&[Choice]>) -> Self {
        let winners: Vec<String> = clans
            .winners()
            .map(|clan| {
                let role = roles
                    .unwrap_or_default()
                    .iter()
                    .find(|role| Some(&role.id) == clan.role_id.as_ref());
                let role = role.map_or_else(
                    || format!("@{}", text("lv_unknown_role_short")),
                    |role| role.name.clone(),
                );
                format!("{} ({role})", clan.name)
            })
            .collect();
        Self {
            is_open: clans.clans_enabled,
            is_on: clans.clan_reward_xp_boost,
            rate: clans.clan_reward_xp_boost_rate.to_string(),
            rate_step: step_of(clans.clan_reward_xp_boost_rate),
            winners: if !winners.is_empty() {
                winners.join(", ")
            } else if clans.had_a_winner() {
                text("lv_winning_clan")
            } else {
                text("lv_waiting_first_season")
            },
        }
    }
}
