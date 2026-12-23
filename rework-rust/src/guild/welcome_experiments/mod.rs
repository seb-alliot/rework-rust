//! `/api/dashboard/guilds/{guild_id}/welcome-experiments`: the A/B tests of
//! the welcome. A test gives each newcomer one of its versions of the welcome
//! message, then compares what became of them. One test runs at a time: two
//! on the same message would spoil each other.
//!
//! The bot gives the versions when members arrive; here the tests are
//! composed, started, stopped and read.
mod results;
mod statistics;
mod versions;

use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::TransactionTrait;

pub use self::results::read as read_results;
use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure, sent_values::cut},
    entities::{
        guild, welcome_config, welcome_experiment as experiment,
        welcome_experiment_assignment as assignment, welcome_thread_config as thread_config,
    },
};

/// The module, and its section.
const WELCOME: &str = "welcome_goodbye";
const DRAFT: &str = "DRAFT";
const RUNNING: &str = "RUNNING";
const STOPPED: &str = "STOPPED";
/// What a test can compare its versions on: who is still there after 1, 7 or
/// 30 days, or who wrote in their first week.
const METRICS: [&str; 4] = ["retained_d1", "retained_d7", "retained_d30", "activated_d7"];
const USUAL_METRIC: &str = "retained_d7";
const MOST_LISTED: u64 = 50;
const LONGEST_NAME: usize = 80;
const LONGEST_HYPOTHESIS: usize = 500;

/// What the member is about to do.
#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Refuses a server where the module is off, and what the member may not do
/// there. Gives whether they may change the tests.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<bool, Failure> {
    let rights = Sections::of(db, member, WELCOME).await?.rights(WELCOME);
    let is_admin = member.access.can_manage_settings();
    if !is_admin {
        match doing {
            Doing::Reading if !rights.can_view => return Err(sections::closed(WELCOME)),
            Doing::Writing if !rights.can_configure => return Err(sections::admins_only()),
            Doing::Removing if !rights.can_delete => return Err(sections::admins_only()),
            _ => {}
        }
    }
    Ok(is_admin || rights.can_configure)
}

#[derive(Deserialize)]
pub struct ExperimentInPath {
    experiment_id: String,
}

/// The test `experiment_id` of the server.
async fn experiment_of<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    experiment_id: &str,
) -> Result<experiment::Model, Failure> {
    experiment::Entity::find_by_id(experiment_id)
        .filter(experiment::Column::GuildId.eq(guild_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.welcome_test_not_found"))
}

/// `GET /welcome-experiments`: the tests, the latest first, each with how many
/// newcomers got each version, and the welcome as it is set today.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let can_edit = enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let experiments = experiment::Entity::find()
        .filter(experiment::Column::GuildId.eq(guild_id))
        .order_by_desc(experiment::Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(db);
    let given = assignment::Entity::find()
        .select_only()
        .columns([
            assignment::Column::ExperimentId,
            assignment::Column::VariantKey,
        ])
        .column_as(assignment::Column::Id.count(), "given")
        .filter(assignment::Column::GuildId.eq(guild_id))
        .group_by(assignment::Column::ExperimentId)
        .group_by(assignment::Column::VariantKey)
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let welcome = welcome_config::Entity::find_by_id(guild_id).one(db);
    let (experiments, given, welcome) = tokio::try_join!(experiments, given, welcome)?;

    let experiments: Vec<Value> = experiments
        .iter()
        .map(|experiment| {
            let assigned: Map<String, Value> = given
                .iter()
                .filter(|(of, ..)| *of == experiment.id)
                .map(|(_, version, given)| (version.clone(), json!(given)))
                .collect();
            let mut shown = shown(experiment);
            shown["assigned"] = Value::Object(assigned);
            shown
        })
        .collect();
    let welcome = welcome.map_or_else(
        || {
            json!({
                "welcomeEnabled": false,
                "welcomeChannelId": null,
                "welcomeMessage": "",
                "welcomeImageEnabled": false,
            })
        },
        |welcome| {
            json!({
                "welcomeEnabled": welcome.welcome_enabled,
                "welcomeChannelId": welcome.welcome_channel_id,
                "welcomeMessage": welcome.welcome_message,
                "welcomeImageEnabled": welcome.welcome_image_enabled,
            })
        },
    );
    let answer = json!({ "experiments": experiments, "welcome": welcome, "canEdit": can_edit });
    Ok(Json(answer).into_response())
}

/// `POST /welcome-experiments`: a draft.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let name = written(body.get("name"), LONGEST_NAME).ok_or_else(nameless)?;
    let versions = versions::read(body.get("variants"))?;
    let created = experiment::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        name: Set(name),
        hypothesis: Set(written(body.get("hypothesis"), LONGEST_HYPOTHESIS)),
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
    let mut shown = shown(&created);
    shown["assigned"] = json!({});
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
    let existing = experiment_of(db, &member.guild_id, &experiment_id).await?;
    let is_draft = existing.status == DRAFT;
    let mut changed: experiment::ActiveModel = existing.into();
    changed.updated_at = Set(now());
    if let Some(name) = body.get("name") {
        changed.name = Set(written(Some(name), LONGEST_NAME).ok_or_else(nameless)?);
    }
    if let Some(hypothesis) = body.get("hypothesis") {
        changed.hypothesis = Set(written(Some(hypothesis), LONGEST_HYPOTHESIS));
    }
    let (versions, metric) = (body.get("variants"), body.get("primaryMetric"));
    if (versions.is_some() || metric.is_some()) && !is_draft {
        return Err(refused(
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
    let changed = changed.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "experiment": shown(&changed) })).into_response())
}

/// `POST /welcome-experiments/{experiment_id}/start`: from then on, the bot
/// gives one of its versions to each newcomer.
pub async fn start(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();

    let transaction = db.begin().await?;
    // The server is held meanwhile: two tests started at once would both run.
    guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let existing = experiment_of(&transaction, guild_id, &experiment_id).await?;
    if existing.status != DRAFT {
        return Err(refused(StatusCode::CONFLICT, "api.welcome_test_not_draft"));
    }
    let running = experiment::Entity::find()
        .select_only()
        .column(experiment::Column::Name)
        .filter(experiment::Column::GuildId.eq(guild_id))
        .filter(experiment::Column::Status.eq(RUNNING))
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    if let Some(running) = running {
        let why = tf("api.welcome_test_already_running", &[running]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let mut started: experiment::ActiveModel = existing.into();
    started.status = Set(RUNNING.to_string());
    started.started_at = Set(Some(now()));
    started.updated_at = Set(now());
    let started = started.update(&transaction).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    let details = format!("« {} ».", started.name);
    note(db, &member, "Lancement test A/B accueil", &details).await;
    Ok(Json(json!({ "experiment": shown(&started) })).into_response())
}

/// `POST /welcome-experiments/{experiment_id}/stop`
pub async fn stop(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    experiment_of(db, guild_id, &experiment_id).await?;
    // Only a running test stops, even if another request just stopped it.
    let stopped = experiment::Entity::update_many()
        .set(experiment::ActiveModel {
            status: Set(STOPPED.to_string()),
            stopped_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(experiment::Column::Id.eq(experiment_id.as_str()))
        .filter(experiment::Column::GuildId.eq(guild_id))
        .filter(experiment::Column::Status.eq(RUNNING))
        .exec(db)
        .await?;
    if stopped.rows_affected == 0 {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.welcome_test_not_running",
        ));
    }
    forget_server_at_once(&engine, guild_id).await;
    let stopped = experiment_of(db, guild_id, &experiment_id).await?;
    let details = format!("« {} ».", stopped.name);
    note(db, &member, "Arrêt test A/B accueil", &details).await;
    Ok(Json(json!({ "experiment": shown(&stopped) })).into_response())
}

/// `POST /welcome-experiments/{experiment_id}/ship` with `{ variantKey }`: the
/// version becomes the server's welcome, and the test stops.
pub async fn ship(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ExperimentInPath { experiment_id }): Path<ExperimentInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let existing = experiment_of(db, guild_id, &experiment_id).await?;
    let asked = body.get("variantKey").and_then(Value::as_str);
    let version = versions::read(Some(&existing.variants))?
        .into_iter()
        .find(|version| Some(version.key) == asked)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.welcome_test_version_unknown"))?;

    let transaction = db.begin().await?;
    // What the version leaves to the settings stays as it is.
    let mut welcome = welcome_config::ActiveModel {
        ..Default::default()
    };
    if let Some(message) = &version.message {
        welcome.welcome_message = Set(message.clone());
    }
    if let Some(image_enabled) = version.image_enabled {
        welcome.welcome_image_enabled = Set(image_enabled);
    }
    if version.message.is_some() || version.image_enabled.is_some() {
        welcome_config::Entity::update_many()
            .set(welcome)
            .filter(welcome_config::Column::GuildId.eq(guild_id))
            .exec(&transaction)
            .await?;
    }
    if version.thread_enabled == Some(false) {
        thread_config::Entity::update_many()
            .set(thread_config::ActiveModel {
                enabled: Set(false),
                ..Default::default()
            })
            .filter(thread_config::Column::GuildId.eq(guild_id))
            .exec(&transaction)
            .await?;
    }
    let was_stopped = existing.stopped_at.is_some();
    let name = existing.name.clone();
    let mut shipped: experiment::ActiveModel = existing.into();
    shipped.status = Set(STOPPED.to_string());
    shipped.winner_key = Set(Some(version.key.to_string()));
    shipped.updated_at = Set(now());
    if !was_stopped {
        shipped.stopped_at = Set(Some(now()));
    }
    shipped.update(&transaction).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    let details = format!(
        "« {} » du test « {name} » devient l'accueil du serveur.",
        version.name
    );
    note(db, &member, "Version d’accueil appliquée", &details).await;
    Ok(done())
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
        return Err(refused(StatusCode::CONFLICT, "api.welcome_test_running"));
    }
    forget_server_at_once(&engine, guild_id).await;
    let details = format!("« {} ».", existing.name);
    note(db, &member, "Suppression test A/B accueil", &details).await;
    Ok(done())
}

/// A text really written, without the spaces around it and cut to `longest`.
fn written(value: Option<&Value>, longest: usize) -> Option<String> {
    let text = value?.as_str()?.trim();
    (!text.is_empty()).then(|| cut(text, longest).to_string())
}

/// What the test measures, the usual one for anything unknown.
fn metric_in(value: Option<&Value>) -> &'static str {
    let asked = value.and_then(Value::as_str);
    METRICS
        .into_iter()
        .find(|metric| Some(*metric) == asked)
        .unwrap_or(USUAL_METRIC)
}

fn shown(experiment: &experiment::Model) -> Value {
    json!({
        "id": experiment.id,
        "guildId": experiment.guild_id,
        "name": experiment.name,
        "hypothesis": experiment.hypothesis,
        "status": experiment.status,
        "primaryMetric": experiment.primary_metric,
        "variants": experiment.variants,
        "winnerKey": experiment.winner_key,
        "startedAt": experiment.started_at.as_ref().map(iso_date),
        "stoppedAt": experiment.stopped_at.as_ref().map(iso_date),
        "createdById": experiment.created_by_id,
        "createdAt": iso_date(&experiment.created_at),
        "updatedAt": iso_date(&experiment.updated_at),
    })
}

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn nameless() -> Failure {
    refused(StatusCode::BAD_REQUEST, "api.welcome_test_nameless")
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Accueil",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
