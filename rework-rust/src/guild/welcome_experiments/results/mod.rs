//! `GET /welcome-experiments/{experiment_id}/results`: what each version did
//! to the newcomers who got it. Nothing is collected for the test: it reads
//! what the bot already keeps of each member, when they left and how much
//! they wrote each day.
mod newcomers;

use std::collections::BTreeMap;

use runique::prelude::*;

use super::{
    Doing, ExperimentInPath, METRICS, USUAL_METRIC, enter, experiment_of,
    statistics::{
        Comparison, DECISION_THRESHOLD, Measured, SMALLEST_SAMPLE, compare, sample_needed,
    },
    versions::{self, Version},
};
use base_web::response::Failure;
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
struct Summary<'a> {
    variants: Vec<MeasuredVersion<'a>>,
    primary_metric: &'a str,
    recommendation: Recommendation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeasuredVersion<'a> {
    key: &'static str,
    name: &'a str,
    weight: i64,
    assigned: usize,
    messages_first_week: Option<f64>,
    metrics: BTreeMap<&'static str, MetricResult>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MetricResult {
    eligible: i64,
    success: i64,
    rate: Option<f64>,
    /// `None` for the control itself.
    vs_control: Option<Comparison>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recommendation {
    status: &'static str,
    winner_key: Option<&'static str>,
    needed_per_variant: Option<i64>,
}

/// What each version measured, and what to do with the test.
fn summary<'a>(
    versions: &'a [Version],
    newcomers: &[Newcomer],
    metric: &'a str,
    now: i64,
) -> Summary<'a> {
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
    let mut variants = Vec::with_capacity(versions.len());
    for (index, (version, (assigned, by_metric, messages))) in
        versions.iter().zip(&measured).enumerate()
    {
        let mut metrics = BTreeMap::new();
        for (at, name) in METRICS.into_iter().enumerate() {
            let own = by_metric[at];
            let vs_control = (index > 0).then(|| compare(control[at], own));
            if at == primary
                && let Some(against) = &vs_control
            {
                chances.push((version.key, against.chance_to_beat));
            }
            let result = MetricResult {
                eligible: own.eligible,
                success: own.success,
                rate: own.rate(),
                vs_control,
            };
            metrics.insert(name, result);
        }
        variants.push(MeasuredVersion {
            key: version.key,
            name: &version.name,
            weight: version.weight,
            assigned: *assigned,
            messages_first_week: *messages,
            metrics,
        });
    }

    let on_primary: Vec<Measured> = measured.iter().map(|(_, by, _)| by[primary]).collect();
    let needed = on_primary[0].rate().and_then(sample_needed);
    let (status, winner_key) = verdict(versions[0].key, &on_primary, &chances, needed);
    Summary {
        variants,
        primary_metric: metric,
        recommendation: Recommendation {
            status,
            winner_key,
            needed_per_variant: needed,
        },
    }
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
