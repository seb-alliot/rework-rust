//! What each level asks for, and the roles it gives.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*};

use crate::{
    answer::{Answer, Clans, Config, RoleResync},
    level_curve::{EXPONENT_STEPS, LevelCurve, PACE_STEPS, USUAL},
    step_of,
    steps::names,
};
use form_shared::settings_parts::{ON, field_text};
use guild_leveling::formulaires::{LevelSteps, RoleReward};
use pages_core::dashboard::shared::{
    forms::{
        form_choices::{self, Choice},
        shown_choices::Slider,
    },
    page::member_visit::Visit,
    writing::translated_texts::{Texts, number, text, text_with, texts},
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
    "lv_unknown_role",
];

/// How many messages a day, and their texts.
const ACTIVITIES: [(&str, &str); 3] = [
    ("10", "lv_estimate_activity_low"),
    ("30", "lv_estimate_activity_mid"),
    ("100", "lv_estimate_activity_high"),
];
const USUAL_ACTIVITY: &str = "30";

/// The field of the bonus of the clan.
const RATE: &str = "clanRewardXpBoostRate";

/// The length of a common message, for the bonus of the long ones.
const COMMON_LENGTH: f64 = 100.0;

#[derive(Serialize)]
pub struct Progression {
    form: LevelSteps,
    exponent_step: &'static str,
    pace: Slider,
    steepness: Slider,
    /// The fields of the usual curve.
    usual: Value,
    drawn: Drawn,
    activities: Vec<Activity>,
    activity: &'static str,
    resync: Resync,
    /// `None` when the bot doesn't answer.
    boost: Option<Boost>,
    stacks_rewards: bool,
    rewards: Rewards,
}

/// The roles the levels give, each saved alone.
#[derive(Serialize)]
pub struct Rewards {
    form: RoleReward,
    rows: Vec<RewardRow>,
    roles: Vec<Choice>,
}

/// The roles left to put right after a change of the curve.
#[derive(Serialize)]
pub struct Resync {
    is_shown: bool,
    pub is_running: bool,
    title: String,
    progress: String,
}

impl Resync {
    pub fn of(resync: &RoleResync) -> Self {
        let pending = number(resync.pending);
        Self {
            is_shown: resync.pending > 0,
            is_running: resync.running,
            title: text_with("lv_role_resync_title", &[("count", &pending)]),
            progress: text_with(
                "lv_role_resync_progress",
                &[("done", &number(resync.done)), ("total", &pending)],
            ),
        }
    }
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
    rate_error: String,
    rate: String,
    rate_step: &'static str,
    winners: String,
}

#[derive(Serialize)]
pub struct RewardRow {
    id: String,
    level: i64,
    role: String,
    is_gone: bool,
}

/// `sent`: the form that was refused.
pub async fn load(
    visit: &Visit,
    answer: &Answer,
    request: &Page,
    sent: Option<LevelSteps>,
) -> Progression {
    let config = &answer.config;
    let (roles, clans, resync) = tokio::join!(
        form_choices::roles(visit),
        visit.ask_bot::<Clans>("/clans"),
        visit.ask_bot::<RoleResync>("/leveling/role-resync"),
    );
    let known = roles.as_deref();
    let names_of_roles = known.unwrap_or_default().iter();
    Progression {
        exponent_step: step_of(config.curve_exponent),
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
        resync: Resync::of(&resync.unwrap_or_default()),
        boost: clans
            .as_ref()
            .map(|clans| Boost::of(clans, known, sent.as_ref())),
        rewards: rewards(answer, known, request),
        stacks_rewards: sent.as_ref().map_or(config.stack_rewards, |sent| {
            field_text(sent.forms(), "stackRewards") == ON
        }),
        form: sent.unwrap_or_else(|| config.form(request, LevelSteps::NAME)),
    }
}

/// `known`: the roles of the server, `None` when Discord doesn't answer.
pub fn rewards(answer: &Answer, known: Option<&[Choice]>, request: &Page) -> Rewards {
    let mut rows: Vec<RewardRow> = answer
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
    rows.sort_by_key(|reward| reward.level);
    Rewards {
        form: request.form(RoleReward::NAME),
        rows,
        roles: known.unwrap_or_default().to_vec(),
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
    fn of(clans: &Clans, roles: Option<&[Choice]>, sent: Option<&LevelSteps>) -> Self {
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
            is_on: sent.map_or(clans.clan_reward_xp_boost, |sent| {
                field_text(sent.forms(), "clanRewardXpBoost") == ON
            }),
            rate: sent.map_or_else(
                || clans.clan_reward_xp_boost_rate.to_string(),
                |sent| field_text(sent.forms(), RATE).to_string(),
            ),
            rate_error: sent
                .and_then(|sent| sent.forms().errors().remove(RATE))
                .unwrap_or_default(),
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
