//! Creating a test, changing it and removing it.
use std::collections::BTreeMap;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
};

use super::{
    DRAFT, Doing, ExperimentInPath, ListedExperiment, METRICS, RUNNING, USUAL_METRIC, enter,
    experiment_of, note, shown_experiment, versions,
};
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::sent_values::cut_text;
use entities_channels::welcome_experiment as experiment;
use guild_core::{access::Own, hold_server};

pub(super) const LONGEST_NAME: usize = 80;

const LONGEST_HYPOTHESIS: usize = 500;

/// `POST /welcome-experiments`: a draft.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let name = non_empty_text(body.get("name"), LONGEST_NAME).ok_or_else(nameless)?;
    let versions = versions::read(body.get("variants"))?;
    let created = experiment::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        name: Set(name),
        hypothesis: Set(non_empty_text(body.get("hypothesis"), LONGEST_HYPOTHESIS)),
        primary_metric: Set(metric_in(body.get("primaryMetric")).to_string()),
        variants: Set(json!(versions)),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let details = format!("« {} ».", created.name);
    note(db, &member, "Création test A/B accueil", &details).await;
    let shown = ListedExperiment {
        experiment: shown_experiment(&created),
        assigned: BTreeMap::new(),
    };
    Ok((StatusCode::CREATED, Json(json!({ "experiment": shown }))).into_response())
}

/// `PATCH /welcome-experiments/{experiment_id}`: its name and its hypothesis
/// at any time; its versions and what it measures while it is a draft, since
/// changing them on the way would spoil the comparison.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let transaction = db.begin().await?;
    // It isn't started while its versions change.
    hold_server(&transaction, &member.guild_id).await?;
    let existing = experiment_of(&transaction, &member.guild_id, &experiment_id).await?;
    let is_draft = existing.status == DRAFT;
    let mut changed: experiment::ActiveModel = existing.into();
    changed.updated_at = Set(now());
    if let Some(name) = body.get("name") {
        changed.name = Set(non_empty_text(Some(name), LONGEST_NAME).ok_or_else(nameless)?);
    }
    if let Some(hypothesis) = body.get("hypothesis") {
        changed.hypothesis = Set(non_empty_text(Some(hypothesis), LONGEST_HYPOTHESIS));
    }
    let (versions, metric) = (body.get("variants"), body.get("primaryMetric"));
    if (versions.is_some() || metric.is_some()) && !is_draft {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.welcome_test_versions_locked",
        ));
    }
    if versions.is_some() {
        changed.variants = Set(json!(versions::read(versions)?));
    }
    if metric.is_some() {
        changed.primary_metric = Set(metric_in(metric).to_string());
    }
    let changed = changed.update(&transaction).await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "experiment": shown_experiment(&changed) })).into_response())
}

/// `DELETE /welcome-experiments/{experiment_id}`: not while it runs.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let guild_id = member.guild_id.as_str();
    let existing = experiment_of(db, guild_id, &experiment_id).await?;
    // Checked by the removal itself: a test started meanwhile stays.
    let removed = experiment::Entity::delete_many()
        .filter(experiment::Column::Id.eq(experiment_id.as_str()))
        .filter(experiment::Column::GuildId.eq(guild_id))
        .filter(experiment::Column::Status.ne(RUNNING))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.welcome_test_running",
        ));
    }
    forget_server_at_once(&engine, guild_id).await;
    let details = format!("« {} ».", existing.name);
    note(db, &member, "Suppression test A/B accueil", &details).await;
    Ok(done())
}

/// A text really written, without the spaces around it and cut to `longest`.
fn non_empty_text(value: Option<&Value>, longest: usize) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| cut_text(text, longest).to_string())
}

/// What the test measures, the usual one for anything unknown.
fn metric_in(value: Option<&Value>) -> &'static str {
    let asked = value.and_then(Value::as_str);
    METRICS
        .into_iter()
        .find(|metric| Some(*metric) == asked)
        .unwrap_or(USUAL_METRIC)
}

fn nameless() -> Failure {
    Failure::wrong("api.welcome_test_nameless")
}
