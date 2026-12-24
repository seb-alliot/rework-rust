//! `GET /welcome-experiments/{experiment_id}/results`: what each version did
//! to the newcomers who got it. Nothing is collected for the test: it reads
//! what the bot already keeps of each member, when they left and how much
//! they wrote each day.
mod newcomers;

use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::{
    Doing, ExperimentInPath, METRICS, USUAL_METRIC, enter, experiment_of,
    statistics::{DECISION_THRESHOLD, Measured, SMALLEST_SAMPLE, compare, sample_needed},
    versions::{self, Version},
};
use base::common::web::response::Failure;
use guild_core::access::InGuild;
use newcomers::{Newcomer, messages_first_week, newcomers_of};

/// Days of messages kept for each newcomer.
const DAYS_FOLLOWED: i64 = 31;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let experiment = experiment_of(db, &member.guild_id, &experiment_id).await?;
    let versions = versions::read(Some(&experiment.variants))?;
    let metric = METRICS
        .into_iter()
        .find(|metric| *metric == experiment.primary_metric)
        .unwrap_or(USUAL_METRIC);
    let newcomers = newcomers_of(db, &member.guild_id, &experiment.id).await?;
    let now = Utc::now().timestamp_millis();
    Ok(Json(summary(&versions, &newcomers, metric, now)).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSummary {
    pub uplift: Option<f64>,
    pub chance_to_beat: Option<f64>,
    pub p_value: Option<f64>,
}

/// What each version measured, and what to do with the test.
fn summary(versions: &[Version], newcomers: &[Newcomer], metric: &str, now: i64) -> Value {
    let measured: Vec<(usize, [Measured; 4], Option<f64>)> = versions
        .iter()
        .map(|version| {
            let own: Vec<&Newcomer> = newcomers
                .iter()
                .filter(|newcomer| newcomer.version == version.key)
                .collect();
            let by_metric = METRICS.map(|metric| measure(&own, metric, now));
            (own.len(), by_metric, messages_first_week(&own, now))
        })
        .collect();
    // The first version is the control the others are compared to.
    let control = measured[0].1;
    let primary = METRICS
        .iter()
        .position(|known| *known == metric)
        .unwrap_or(1);

    let mut chances = Vec::new();
    let shown: Vec<Value> = versions
        .iter()
        .zip(&measured)
        .enumerate()
        .map(|(index, (version, (given, by_metric, messages)))| {
            let mut metrics = Map::new();
            for (at, name) in METRICS.into_iter().enumerate() {
                let own = by_metric[at];
                let against = (index > 0).then(|| compare(control[at], own));
                if at == primary && index > 0 {
                    let chance = against.as_ref().and_then(|against| against.chance_to_beat);
                    chances.push((version.key, chance));
                }
                let against = against.map(|against| ListedSummary {
                    uplift: against.uplift,
                    chance_to_beat: against.chance_to_beat,
                    p_value: against.p_value,
                });
                let result = json!({
                    "eligible": own.eligible,
                    "success": own.success,
                    "rate": own.rate(),
                    "vsControl": against,
                });
                metrics.insert(name.to_string(), result);
            }
            json!({
                "key": version.key,
                "name": version.name,
                "weight": version.weight,
                "assigned": given,
                "messagesFirstWeek": messages,
                "metrics": metrics,
            })
        })
        .collect();

    let on_primary: Vec<Measured> = measured.iter().map(|(_, by, _)| by[primary]).collect();
    let needed = on_primary[0].rate().and_then(sample_needed);
    let (status, winner) = verdict(versions[0].key, &on_primary, &chances, needed);
    json!({
        "variants": shown,
        "primaryMetric": metric,
        "recommendation": {
            "status": status,
            "winnerKey": winner,
            "neededPerVariant": needed,
        },
    })
}

/// What to do with the test: keep collecting, ship a version, keep the
/// control, or stop for lack of a difference.
fn verdict(
    control: &'static str,
    on_primary: &[Measured],
    chances: &[(&'static str, Option<f64>)],
    needed: Option<i64>,
) -> (&'static str, Option<&'static str>) {
    if on_primary.iter().any(|one| one.eligible < SMALLEST_SAMPLE) {
        return ("collecting", None);
    }
    // The first of the best: as the versions are listed.
    let mut best: Option<(&'static str, f64)> = None;
    for (key, chance) in chances {
        if let Some(chance) = *chance
            && best.is_none_or(|(_, highest)| chance > highest)
        {
            best = Some((*key, chance));
        }
    }
    if let Some((key, chance)) = best
        && chance >= DECISION_THRESHOLD
    {
        return ("winner", Some(key));
    }
    let all_lose = chances
        .iter()
        .all(|(_, chance)| chance.is_some_and(|chance| chance <= 1.0 - DECISION_THRESHOLD));
    if all_lose {
        return ("control_wins", Some(control));
    }
    let is_enough =
        needed.is_some_and(|needed| on_primary.iter().all(|one| one.eligible >= needed));
    if is_enough {
        ("no_difference", None)
    } else {
        ("collecting", None)
    }
}

fn measure(newcomers: &[&Newcomer], metric: &str, now: i64) -> Measured {
    let mut measured = Measured::default();
    for succeeded in newcomers
        .iter()
        .filter_map(|one| one.succeeded(metric, now))
    {
        measured.eligible += 1;
        measured.success += i64::from(succeeded);
    }
    measured
}
