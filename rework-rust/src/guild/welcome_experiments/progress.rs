//! Starting a test, stopping it and keeping one version.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};
use sea_orm::TransactionTrait;

use super::{
    DRAFT, Doing, ExperimentInPath, RUNNING, STOPPED, answer_ok, enter, experiment_as_json,
    experiment_of, note, refused, versions,
};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure},
    },
};
use entities_channels::welcome_experiment as experiment;
use entities_servers::{guild, welcome_config, welcome_thread_config as thread_config};
use guild_core::access::Own;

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
    Ok(Json(json!({ "experiment": experiment_as_json(&started) })).into_response())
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
    Ok(Json(json!({ "experiment": experiment_as_json(&stopped) })).into_response())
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
    Ok(answer_ok())
}
