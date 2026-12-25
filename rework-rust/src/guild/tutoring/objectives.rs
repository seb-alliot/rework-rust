//! `/tutoring/items`: what a newcomer has to reach, for every tutoring or
//! for those of one pole and grade.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, enter, note, tutoring_changes::non_empty_text};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        web::{request::JsonBody, response::Failure},
        writing::format::{is_discord_id, iso_date},
    },
    discord::{rights::bot_rights, server_content::server},
};
use entities_team::{
    staff_hierarchy as pole,
    tutoring_item::{ActiveModel, Column, Entity, Model},
};
use guild_core::access::{InGuild, Own};

const LONGEST_TITLE: usize = 200;
const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 1000;
const LONGEST_SECTION: usize = 60;
const USUAL_CATEGORY: &str = "Général";

#[derive(Deserialize)]
pub struct ObjectiveInPath {
    item_id: String,
}

pub(super) fn objective_as_json(objective: &Model) -> Value {
    json!({
        "id": objective.id,
        "guildId": objective.guild_id,
        "category": objective.category,
        "title": objective.title,
        "description": objective.description,
        "sortOrder": objective.sort_order,
        "hierarchyId": objective.hierarchy_id,
        "grade": objective.grade,
        "grantRoleIds": objective.grant_role_ids.as_deref().unwrap_or_default(),
        "grantDashboardSection": objective.grant_dashboard_section,
        "createdAt": iso_date(&objective.created_at),
        "updatedAt": iso_date(&objective.updated_at),
    })
}

/// `GET /tutoring/items`, in the order the server gave them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let objectives = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::SortOrder)
        .all(db)
        .await?;
    let items: Vec<_> = objectives.iter().map(objective_as_json).collect();
    Ok(Json(json!({ "items": items })).into_response())
}

/// Refuses a role the bot can't give: reaching the objective would then give
/// nothing, without a word. When Discord doesn't answer, the roles are taken
/// as they are.
async fn check_roles(guild_id: &str, role_ids: &[String]) -> Result<(), Failure> {
    if role_ids.is_empty() {
        return Ok(());
    }
    let (asked, bot) = tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id));
    let asked = asked.ok();
    let known = asked.as_deref().and_then(Option::as_ref);
    let (Some(known), Some(bot)) = (known, &bot) else {
        return Ok(());
    };
    let can_be_given = |role_id: &String| {
        let role = known.roles.iter().find(|role| role.id == *role_id);
        role_id != guild_id && role.is_some_and(|role| bot.is_over(role))
    };
    if role_ids.iter().all(can_be_given) {
        Ok(())
    } else {
        let why = t("api.tutoring_role_out_of_reach");
        Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
    }
}

/// `POST /tutoring/items`: adds an objective, or changes the one `id` names.
pub async fn save_objective(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;
    let title = non_empty_text(body.get("title"), LONGEST_TITLE).ok_or_else(|| {
        Failure::refused(
            StatusCode::BAD_REQUEST,
            &t("api.tutoring_objective_title_missing"),
        )
    })?;
    let category = non_empty_text(body.get("category"), LONGEST_NAME)
        .unwrap_or_else(|| USUAL_CATEGORY.to_string());
    let changed_id = body.get("id").and_then(Value::as_str);
    if let Some(id) = changed_id {
        let known = Entity::find_by_id(id)
            .filter(Column::GuildId.eq(data_id.as_str()))
            .count(db)
            .await?;
        if known == 0 {
            let why = t("api.tutoring_objective_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
    }
    // A pole of another server, or one that is gone, stands for all of them.
    let pole_id = body.get("hierarchyId").and_then(Value::as_str);
    let pole_id = match pole_id.filter(|id| !id.is_empty()) {
        Some(id) => {
            pole::Entity::find_by_id(id)
                .select_only()
                .column(pole::Column::Id)
                .filter(pole::Column::GuildId.eq(data_id.as_str()))
                .into_tuple::<String>()
                .one(db)
                .await?
        }
        None => None,
    };
    let role_ids = body.get("grantRoleIds").and_then(Value::as_array);
    let role_ids: Option<Vec<String>> = role_ids.map(|sent| {
        let ids = sent.iter().filter_map(Value::as_str);
        ids.filter(|id| is_discord_id(id))
            .map(str::to_string)
            .collect()
    });
    check_roles(&member.guild_id, role_ids.as_deref().unwrap_or_default()).await?;

    let place = body.get("sortOrder").and_then(Value::as_f64);
    let mut row = ActiveModel {
        category: Set(category),
        title: Set(title),
        description: Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION)),
        sort_order: place.map_or(NotSet, |place| Set(place.floor() as i32)),
        hierarchy_id: Set(pole_id),
        grade: Set(non_empty_text(body.get("grade"), LONGEST_NAME)),
        ..Default::default()
    };
    if let Some(role_ids) = role_ids {
        row.grant_role_ids = Set(Some(role_ids));
    }
    if let Some(section) = body.get("grantDashboardSection") {
        row.grant_dashboard_section = Set(non_empty_text(Some(section), LONGEST_SECTION));
    }
    let (objective, action) = match changed_id {
        Some(id) => {
            row.id = Set(id.to_string());
            (row.update(db).await?, "Objectif de tutorat modifié")
        }
        None => {
            row.guild_id = Set(data_id);
            (row.insert(db).await?, "Objectif de tutorat ajouté")
        }
    };

    let details = format!("« {} » ({}).", objective.title, objective.category);
    note(db, &member, action, &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let made = json!({ "item": objective_as_json(&objective) });
    Ok((StatusCode::CREATED, Json(made)).into_response())
}

/// `DELETE /tutoring/items/{item_id}`, with what tutorings noted about it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ObjectiveInPath { item_id }): Path<ObjectiveInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;

    let Some(objective) = Entity::find()
        .filter(Column::Id.eq(item_id))
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?
    else {
        let why = t("api.tutoring_objective_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Entity::delete_by_id(objective.id.clone()).exec(db).await?;

    let details = format!("« {} ».", objective.title);
    note(db, &member, "Objectif de tutorat supprimé", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
