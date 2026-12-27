//! `/api/admin/analytics/alerts`: when the bot warns Kotbo's administrators,
//! and what it last warned them of.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::OnConflict;
use std::collections::BTreeMap;

use super::Admin;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_measures::acquisition_alert_state::{ActiveModel, Column, Entity};

/// The thresholds share a table with the alerts sent, under their own keys.
const PREFIX: &str = "threshold:";

/// A threshold: its name for the dashboard, its key, what it is when nobody
/// set it, and whether it counts whole things.
struct Threshold {
    name: &'static str,
    key: &'static str,
    usual: f64,
    is_whole: bool,
}

const fn threshold(name: &'static str, key: &'static str, usual: f64, is_whole: bool) -> Threshold {
    Threshold {
        name,
        key,
        usual,
        is_whole,
    }
}

const THRESHOLDS: [Threshold; 8] = [
    threshold(
        "monthlyChurnRatePct",
        "threshold:monthly_churn_rate",
        5.0,
        false,
    ),
    threshold(
        "largeServerChurnMembers",
        "threshold:large_server_members",
        1000.0,
        true,
    ),
    threshold(
        "arrivalsDropPct",
        "threshold:arrivals_drop_pct",
        40.0,
        false,
    ),
    threshold(
        "trialExpiringHours",
        "threshold:trial_expiring_hours",
        48.0,
        true,
    ),
    threshold(
        "churnRateWeeklyPercent",
        "threshold:churn_rate_weekly_percent",
        5.0,
        false,
    ),
    threshold(
        "trialConversionDropPercent",
        "threshold:trial_conversion_drop_percent",
        20.0,
        false,
    ),
    threshold(
        "onboardingCompletionMinPercent",
        "threshold:onboarding_completion_min_percent",
        40.0,
        false,
    ),
    threshold(
        "outOfTierMaxCount",
        "threshold:out_of_tier_max_count",
        10.0,
        true,
    ),
];

/// The value of each threshold, by its name for the dashboard.
type Thresholds = BTreeMap<&'static str, f64>;

/// A line of the table: its key, its date and its value.
type Kept = (String, NaiveDateTime, Option<f64>);

/// The thresholds in force, those nobody set at their usual value.
fn in_force(kept: &[Kept]) -> Thresholds {
    THRESHOLDS
        .iter()
        .map(|threshold| {
            let set = kept.iter().find(|(key, ..)| key == threshold.key);
            let value = set.and_then(|(.., value)| *value);
            let value = value.unwrap_or(threshold.usual);
            let value = if threshold.is_whole {
                super::rounded(value)
            } else {
                value
            };
            (threshold.name, value)
        })
        .collect()
}

async fn thresholds_in_force(db: &ADb) -> Result<Thresholds, DbErr> {
    let kept: Vec<Kept> = Entity::find()
        .filter(Column::Key.is_in(THRESHOLDS.iter().map(|threshold| threshold.key)))
        .select_only()
        .columns([Column::Key, Column::LastFiredAt, Column::LastValue])
        .into_tuple()
        .all(db)
        .await?;
    Ok(in_force(&kept))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdsAnswer<'a> {
    pub thresholds: Thresholds,
    pub recent_alerts: Vec<ListedAlert<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAlert<'a> {
    pub key: &'a str,
    pub last_fired_at: String,
    pub last_value: Option<f64>,
}

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let kept: Vec<Kept> = Entity::find()
        .select_only()
        .columns([Column::Key, Column::LastFiredAt, Column::LastValue])
        .into_tuple()
        .all(&engine.db)
        .await?;
    let alerts: Vec<_> = kept
        .iter()
        .filter(|(key, ..)| !key.starts_with(PREFIX))
        .map(|(key, fired_at, value)| ListedAlert {
            key,
            last_fired_at: iso_date(fired_at),
            last_value: *value,
        })
        .collect();
    let thresholds = in_force(&kept);
    Ok(Json(ThresholdsAnswer {
        thresholds,
        recent_alerts: alerts,
    })
    .into_response())
}

#[derive(Serialize)]
pub struct SaveThresholdsAnswer {
    pub thresholds: Thresholds,
}

/// The thresholds to change, by their names: those left out stay as they are.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let db = &engine.db;
    if !body.is_object() {
        return Err(refused("api.json_invalid"));
    }
    let set_at = now();
    let mut changed = Vec::new();
    for threshold in &THRESHOLDS {
        let Some(sent) = body.get(threshold.name) else {
            continue;
        };
        // Kept without a value, a threshold would fall back to the usual one
        // and nobody would know.
        let value = sent.as_f64().ok_or_else(|| refused("api.value_invalid"))?;
        changed.push(ActiveModel {
            key: Set(threshold.key.to_string()),
            last_fired_at: Set(set_at),
            last_value: Set(Some(value)),
        });
    }

    if !changed.is_empty() {
        let instead = OnConflict::column(Column::Key)
            .update_columns([Column::LastFiredAt, Column::LastValue])
            .to_owned();
        Entity::insert_many(changed)
            .on_conflict(instead)
            .exec_without_returning(db)
            .await?;
    }
    let thresholds = thresholds_in_force(db).await?;
    Ok(Json(SaveThresholdsAnswer { thresholds }).into_response())
}
