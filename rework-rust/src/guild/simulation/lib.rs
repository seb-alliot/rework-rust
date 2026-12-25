//! `/api/dashboard/guilds/{guild_id}/simulation`: the staff simulator. A
//! scenario is a list of fake incidents the bot posts in a sandbox channel; a
//! moderator in training answers each one and gets a score. No sanction is
//! ever applied.
//!
//! Whoever opens the dashboard reads it; only administrators write. The bot
//! runs the sessions: here are its settings, its scenarios and its results.
pub mod formulaires;
mod routes;
mod scenario_rules;
pub mod scenarios;
pub mod sessions;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::OnConflict;

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_team::{simulation_config as config, simulation_scenario as scenario};
use guild_core::{access::InGuild, journal, network::data_server};

/// How long a moderator has to answer an incident, in seconds.
const USUAL_TIMEOUT: i32 = 180;
const SHORTEST_TIMEOUT: f64 = 30.0;
const LONGEST_TIMEOUT: f64 = 900.0;
const MOST_TRAINEE_ROLES: usize = 30;

/// `GET /simulation`: the settings and the scenarios, the last changed first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let settings = config::Entity::find_by_id(data_id.as_str()).one(db);
    let scenarios = scenario::Entity::find()
        .filter(scenario::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(scenario::Column::UpdatedAt)
        .all(db);
    let (settings, scenarios) = tokio::try_join!(settings, scenarios)?;
    let settings = settings.as_ref().map_or_else(
        // A server that never set anything: the simulator is off.
        || {
            json!({
                "guildId": member.guild_id,
                "enabled": false,
                "testChannelId": null,
                "stepTimeoutSeconds": USUAL_TIMEOUT,
                "traineeRoleIds": [],
            })
        },
        settings_as_json,
    );
    let scenarios: Vec<Value> = scenarios.iter().map(scenarios::scenario_as_json).collect();
    Ok(Json(json!({ "config": settings, "scenarios": scenarios })).into_response())
}

/// `PATCH /simulation/config`: only the fields sent and valid are written.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if body.is_null() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let mut changed = config::ActiveModel {
        guild_id: Set(data_id),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut columns = vec![config::Column::UpdatedAt];
    if let Some(enabled) = body.get("enabled").and_then(Value::as_bool) {
        changed.enabled = Set(enabled);
        columns.push(config::Column::Enabled);
    }
    // The sandbox: the only channel a session starts in. `null` removes it.
    match body.get("testChannelId") {
        Some(Value::Null) => {
            changed.test_channel_id = Set(None);
            columns.push(config::Column::TestChannelId);
        }
        Some(Value::String(channel_id)) if is_id(channel_id) => {
            changed.test_channel_id = Set(Some(channel_id.clone()));
            columns.push(config::Column::TestChannelId);
        }
        _ => {}
    }
    let timeout = body.get("stepTimeoutSeconds").and_then(Value::as_f64);
    if let Some(timeout) = timeout.filter(|timeout| timeout.is_finite()) {
        let timeout = timeout.trunc().clamp(SHORTEST_TIMEOUT, LONGEST_TIMEOUT);
        changed.step_timeout_seconds = Set(timeout as i32);
        columns.push(config::Column::StepTimeoutSeconds);
    }
    if let Some(roles) = body.get("traineeRoleIds").and_then(Value::as_array) {
        let roles = roles
            .iter()
            .filter_map(Value::as_str)
            .filter(|role_id| is_id(role_id))
            .take(MOST_TRAINEE_ROLES)
            .map(String::from)
            .collect();
        changed.trainee_role_ids = Set(Some(roles));
        columns.push(config::Column::TraineeRoleIds);
    }
    if columns.len() == 1 {
        return Err(refused(StatusCode::BAD_REQUEST, "api.nothing_to_update"));
    }

    let settings = config::Entity::insert(changed)
        .on_conflict(
            OnConflict::column(config::Column::GuildId)
                .update_columns(columns)
                .to_owned(),
        )
        .exec_with_returning(db)
        .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let channel = settings.test_channel_id.as_deref().unwrap_or("aucun");
    let details = format!("Actif : {}, salon de test : {channel}.", settings.enabled);
    note(db, &member, "Mise à jour simulateur", &details).await;
    Ok(Json(json!({ "config": settings_as_json(&settings) })).into_response())
}

/// A Discord identifier, as the bot accepts them here.
fn is_id(text: &str) -> bool {
    (5..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn settings_as_json(settings: &config::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "enabled": settings.enabled,
        "testChannelId": settings.test_channel_id,
        "stepTimeoutSeconds": settings.step_timeout_seconds,
        "traineeRoleIds": settings.trainee_role_ids.as_deref().unwrap_or_default(),
        "createdAt": iso_date(&settings.created_at),
        "updatedAt": iso_date(&settings.updated_at),
    })
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Staff Simulator",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
