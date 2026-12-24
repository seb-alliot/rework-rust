//! Churn, the advanced reading of the bot over its own window: after how long
//! members leave, how the welcome goes, and who is drifting away.
use runique::prelude::*;

use super::cohorts::Rate;
use crate::{
    drawing::{chart_card::written_number, parts::share_of},
    overview::Ask,
    tools::advanced,
};
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{text, text_with},
};

/// The tenures the bot counts the departures by, in its order, and their names.
const TENURES: [(&str, &str, &str); 4] = [
    ("<7j", "an_adv_bucket_under_7d", "high"),
    ("7-30j", "an_adv_bucket_7_30d", "mid"),
    ("30-90j", "an_adv_bucket_30_90d", "low"),
    ("90j+", "an_adv_bucket_over_90d", "low"),
];

/// `/analytics/advanced?section=churn`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    churn_by_tenure: HashMap<String, f64>,
    at_risk: Vec<AtRisk>,
    onboarding: Onboarding,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct AtRisk {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    active_days30: f64,
    last_active: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Onboarding {
    median_first_message_hours: Option<f64>,
    joined30d: f64,
    completed30d: f64,
    completion_rate: Option<f64>,
}

/// What `components/analytics/churn.html` shows.
#[derive(Serialize)]
pub struct Churn {
    /// Empty when nobody left.
    tenures: Vec<Tenure>,
    first_message: String,
    completion: Option<Rate>,
    completion_detail: String,
    at_risk: Vec<Drifting>,
}

#[derive(Serialize)]
pub struct Tenure {
    pub label: String,
    /// The count and its share: `12 (40%)`.
    pub value: String,
    pub percent: i64,
    /// How worrying: `high`, `mid` or `low`.
    pub level: &'static str,
}

#[derive(Serialize)]
struct Drifting {
    member: ShownMember,
    active_days: String,
    inactive_since: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Churn> {
    let answer: Answer = advanced::read(ask, "churn").await?;
    let onboarding = &answer.onboarding;
    Some(Churn {
        tenures: split(
            TENURES
                .iter()
                .map(|(key, label, level)| {
                    let count = answer.churn_by_tenure.get(*key).copied();
                    (text(label), count.unwrap_or_default(), *level)
                })
                .collect(),
        ),
        first_message: written_hours(onboarding.median_first_message_hours),
        completion: onboarding.completion_rate.map(Rate::of),
        completion_detail: text_with(
            "an_adv_onboarding_completion",
            &[
                ("done", &written_number(onboarding.completed30d)),
                ("total", &written_number(onboarding.joined30d)),
            ],
        ),
        at_risk: answer
            .at_risk
            .iter()
            .map(|member| Drifting {
                member: members.show(
                    &member.user_id,
                    member.name.as_deref(),
                    member.avatar_url.as_deref(),
                ),
                active_days: text_with(
                    "an_adv_active_days",
                    &[("days", &written_number(member.active_days30))],
                ),
                inactive_since: text_with(
                    "an_adv_inactive_since",
                    &[("date", &member.last_active)],
                ),
            })
            .collect(),
    })
}

/// Each part with its share of the whole, rounded; nothing out of nothing.
pub fn split(parts: Vec<(String, f64, &'static str)>) -> Vec<Tenure> {
    let total: f64 = parts.iter().map(|(_, count, _)| count).sum();
    if total == 0.0 {
        return Vec::new();
    }
    parts
        .into_iter()
        .map(|(label, count, level)| {
            let percent = share_of(count, total).round() as i64;
            Tenure {
                label,
                value: format!("{} ({percent}%)", written_number(count)),
                percent,
                level,
            }
        })
        .collect()
}

/// `-`, under an hour, hours up to two days, then days.
fn written_hours(hours: Option<f64>) -> String {
    match hours {
        None => "-".to_string(),
        Some(hours) if hours < 1.0 => text("an_adv_duration_under_hour"),
        Some(hours) if hours < 48.0 => {
            text_with("an_adv_duration_hours", &[("n", &written_number(hours))])
        }
        Some(hours) => text_with(
            "an_adv_duration_days",
            &[("n", &written_number((hours / 24.0).round()))],
        ),
    }
}
