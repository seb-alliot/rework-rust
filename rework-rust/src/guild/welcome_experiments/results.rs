//! `GET /welcome-experiments/{experiment_id}/results`: what each version did
//! to the newcomers who got it. Nothing is collected for the test: it reads
//! what the bot already keeps of each member, when they left and how much
//! they wrote each day.
use chrono::NaiveDate;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Doing, ExperimentInPath, METRICS, USUAL_METRIC, enter, experiment_of,
    statistics::{DECISION_THRESHOLD, Measured, SMALLEST_SAMPLE, compare, sample_needed},
    versions::{self, Version},
};
use crate::{
    common::response::Failure,
    entities::{
        member_daily_stat as daily, member_profile as profile,
        welcome_experiment_assignment as assignment,
    },
    guild::{access::InGuild, network::data_server},
};

const DAY: i64 = 86_400_000;
const WEEK: i64 = 7;
/// What "wrote in their first week" is measured with.
const ACTIVATED: &str = "activated_d7";
const MOST_NEWCOMERS: u64 = 50_000;
/// The members asked for in one request.
const MEMBERS_AT_ONCE: usize = 5_000;
/// Days of messages kept for each newcomer.
const DAYS_FOLLOWED: i64 = 31;

/// What became of a newcomer since they got their version.
struct Newcomer {
    version: String,
    /// In milliseconds, as the day they arrived.
    arrived_at: i64,
    arrived_on: NaiveDate,
    left_at: Option<i64>,
    /// The messages of each day since, the day of arrival being 0.
    messages: HashMap<i64, i64>,
}

impl Newcomer {
    /// Whether they were still there `days` after; `None` while it is too
    /// early to tell.
    fn stayed(&self, days: i64, now: i64) -> Option<bool> {
        let deadline = self.arrived_at + days * DAY;
        (deadline <= now).then(|| self.left_at.is_none_or(|left_at| left_at > deadline))
    }

    /// Whether they wrote in their first `days`.
    fn wrote_within(&self, days: i64, now: i64) -> Option<bool> {
        (self.arrived_at + days * DAY <= now)
            .then(|| (0..days).any(|day| self.messages.get(&day).is_some_and(|count| *count > 0)))
    }

    fn succeeded(&self, metric: &str, now: i64) -> Option<bool> {
        match metric {
            ACTIVATED => self.wrote_within(WEEK, now),
            "retained_d1" => self.stayed(1, now),
            "retained_d30" => self.stayed(30, now),
            _ => self.stayed(WEEK, now),
        }
    }
}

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

/// The newcomers of a test, with when they left and what they wrote.
async fn newcomers_of(
    db: &ADb,
    guild_id: &str,
    experiment_id: &str,
) -> Result<Vec<Newcomer>, DbErr> {
    let given: Vec<(String, String, NaiveDateTime)> = assignment::Entity::find()
        .select_only()
        .columns([
            assignment::Column::UserId,
            assignment::Column::VariantKey,
            assignment::Column::AssignedAt,
        ])
        .filter(assignment::Column::ExperimentId.eq(experiment_id))
        .limit(MOST_NEWCOMERS)
        .into_tuple()
        .all(db)
        .await?;
    let Some(first_day) = given.iter().map(|(.., arrived)| arrived.date()).min() else {
        return Ok(Vec::new());
    };
    let first_day = first_day.format("%Y-%m-%d").to_string();
    let mut newcomers: HashMap<String, Newcomer> = given
        .into_iter()
        .map(|(user_id, version, arrived)| {
            let newcomer = Newcomer {
                version,
                arrived_at: arrived.and_utc().timestamp_millis(),
                arrived_on: arrived.date(),
                left_at: None,
                messages: HashMap::new(),
            };
            (user_id, newcomer)
        })
        .collect();

    // The profiles are kept on the server whose data this one uses; the daily
    // counts stay on each server.
    let data_id = data_server(db, guild_id).await;
    let user_ids: Vec<String> = newcomers.keys().cloned().collect();
    for user_ids in user_ids.chunks(MEMBERS_AT_ONCE) {
        let left = profile::Entity::find()
            .select_only()
            .columns([profile::Column::UserId, profile::Column::GuildLeftAt])
            .filter(profile::Column::GuildId.eq(data_id.as_str()))
            .filter(profile::Column::UserId.is_in(user_ids.iter().map(String::as_str)))
            .into_tuple::<(String, Option<NaiveDateTime>)>()
            .all(db);
        let written = daily::Entity::find()
            .select_only()
            .columns([
                daily::Column::UserId,
                daily::Column::DateKey,
                daily::Column::MessagesCount,
            ])
            .filter(daily::Column::GuildId.eq(guild_id))
            .filter(daily::Column::UserId.is_in(user_ids.iter().map(String::as_str)))
            .filter(daily::Column::DateKey.gte(first_day.as_str()))
            .filter(daily::Column::MessagesCount.gt(0))
            .into_tuple::<(String, String, i32)>()
            .all(db);
        let (left, written) = tokio::try_join!(left, written)?;

        for (user_id, left_at) in left {
            let (Some(newcomer), Some(left_at)) = (newcomers.get_mut(&user_id), left_at) else {
                continue;
            };
            let left_at = left_at.and_utc().timestamp_millis();
            // A departure before the arrival measured belongs to a former stay.
            if left_at >= newcomer.arrived_at {
                newcomer.left_at = Some(left_at);
            }
        }
        for (user_id, day, count) in written {
            let day = NaiveDate::parse_from_str(&day, "%Y-%m-%d").ok();
            let (Some(newcomer), Some(day)) = (newcomers.get_mut(&user_id), day) else {
                continue;
            };
            let day = (day - newcomer.arrived_on).num_days();
            if (0..DAYS_FOLLOWED).contains(&day) {
                *newcomer.messages.entry(day).or_default() += i64::from(count);
            }
        }
    }
    Ok(newcomers.into_values().collect())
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
                let against = against.map(|against| {
                    json!({
                        "uplift": against.uplift,
                        "chanceToBeat": against.chance_to_beat,
                        "pValue": against.p_value,
                    })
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

/// The messages sent on average in the first seven days, to one decimal, by
/// the newcomers arrived at least a week ago.
fn messages_first_week(newcomers: &[&Newcomer], now: i64) -> Option<f64> {
    let sent: Vec<i64> = newcomers
        .iter()
        .filter(|one| one.arrived_at + WEEK * DAY <= now)
        .map(|one| (0..WEEK).filter_map(|day| one.messages.get(&day)).sum())
        .collect();
    if sent.is_empty() {
        return None;
    }
    let average = sent.iter().sum::<i64>() as f64 / sent.len() as f64;
    Some((average * 10.0 + 0.5).floor() / 10.0)
}
