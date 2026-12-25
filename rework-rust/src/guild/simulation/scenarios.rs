//! `/simulation/scenarios`: the exercises an administrator composes.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{note, refused, scenario_rules::issues_of};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure, sent_values::cut_text},
        writing::format::iso_date,
    },
};
use entities_team::simulation_scenario as scenario;
use guild_core::{access::InGuild, network::data_server};

const DIFFICULTIES: [&str; 3] = ["EASY", "MEDIUM", "HARD"];
const USUAL_DIFFICULTY: &str = "MEDIUM";
const LONGEST_TITLE: usize = 120;
const LONGEST_DESCRIPTION: usize = 1000;

#[derive(Deserialize)]
pub struct ScenarioInPath {
    scenario_id: String,
}

/// A scenario as it is sent, checked and cut to what is kept.
struct Sent {
    title: String,
    description: String,
    difficulty: &'static str,
    enabled: bool,
    steps: Value,
    step_count: usize,
}

impl Sent {
    fn read(body: &Value) -> Result<Self, Failure> {
        let title = body.get("title").and_then(Value::as_str);
        let steps = body.get("steps").filter(|steps| steps.is_array());
        let (Some(title), Some(steps)) = (title, steps) else {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.scenario_title_or_steps_missing",
            ));
        };
        let listed = steps.as_array().map_or(&[][..], Vec::as_slice);
        let issues = issues_of(title, listed);
        if !issues.is_empty() {
            let why = json!({ "error": t("api.scenario_invalid"), "issues": issues });
            return Err(Failure::Refused(StatusCode::BAD_REQUEST, why));
        }
        let description = body.get("description").and_then(Value::as_str);
        let difficulty = body.get("difficulty").and_then(Value::as_str);
        Ok(Self {
            title: cut_text(title.trim(), LONGEST_TITLE).to_string(),
            description: cut_text(description.unwrap_or_default(), LONGEST_DESCRIPTION).to_string(),
            difficulty: DIFFICULTIES
                .into_iter()
                .find(|known| Some(*known) == difficulty)
                .unwrap_or(USUAL_DIFFICULTY),
            // On unless it is turned off.
            enabled: body.get("enabled") != Some(&Value::Bool(false)),
            steps: steps.clone(),
            step_count: listed.len(),
        })
    }

    fn told(&self) -> String {
        format!("« {} », {} étape(s).", self.title, self.step_count)
    }
}

/// `POST /simulation/scenarios`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sent = Sent::read(&body)?;
    let details = sent.told();
    let created = scenario::ActiveModel {
        guild_id: Set(data_server(db, &member.guild_id).await),
        title: Set(sent.title),
        description: Set(sent.description),
        difficulty: Set(sent.difficulty.to_string()),
        enabled: Set(sent.enabled),
        steps: Set(sent.steps),
        created_by_id: Set(Some(member.session.user_id.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    note(db, &member, "Création scénario", &details).await;
    let answer = json!({ "scenario": scenario_as_json(&created) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PUT /simulation/scenarios/{scenario_id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ScenarioInPath { scenario_id }): Path<ScenarioInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sent = Sent::read(&body)?;
    let details = sent.told();
    let data_id = data_server(db, &member.guild_id).await;
    let changed = scenario::Entity::update_many()
        .set(scenario::ActiveModel {
            title: Set(sent.title),
            description: Set(sent.description),
            difficulty: Set(sent.difficulty.to_string()),
            enabled: Set(sent.enabled),
            steps: Set(sent.steps),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(scenario::Column::Id.eq(scenario_id.as_str()))
        .filter(scenario::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if changed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    // Removed meanwhile by someone else: there is nothing left to show.
    let changed = scenario::Entity::find_by_id(scenario_id)
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    note(db, &member, "Mise à jour scénario", &details).await;
    Ok(Json(json!({ "scenario": scenario_as_json(&changed) })).into_response())
}

/// `DELETE /simulation/scenarios/{scenario_id}`: its sessions go with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ScenarioInPath { scenario_id }): Path<ScenarioInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let removed = scenario::Entity::delete_many()
        .filter(scenario::Column::Id.eq(scenario_id.as_str()))
        .filter(scenario::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    let details = format!("Scénario {scenario_id} supprimé.");
    note(db, &member, "Suppression scénario", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `PATCH /simulation/scenarios`: what is wrong in the scenario being
/// composed. Nothing is saved.
pub async fn validate(_member: InGuild, JsonBody(body): JsonBody) -> Response {
    let title = match body.get("title") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(title)) => title.clone(),
        Some(other) => other.to_string(),
    };
    let steps = body.get("steps").and_then(Value::as_array);
    let issues = issues_of(&title, steps.map_or(&[][..], Vec::as_slice));
    Json(json!({ "issues": issues })).into_response()
}

pub fn scenario_as_json(scenario: &scenario::Model) -> Value {
    json!({
        "id": scenario.id,
        "guildId": scenario.guild_id,
        "title": scenario.title,
        "description": scenario.description,
        "difficulty": scenario.difficulty,
        "enabled": scenario.enabled,
        "steps": scenario.steps,
        "createdById": scenario.created_by_id,
        "createdAt": iso_date(&scenario.created_at),
        "updatedAt": iso_date(&scenario.updated_at),
    })
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.scenario_not_found")
}
