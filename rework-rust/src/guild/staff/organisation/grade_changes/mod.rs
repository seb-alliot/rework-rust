//! `/staff/roles`: adding, changing, ordering and removing the grades of the
//! staff. Nothing here touches the Discord role a grade stands for.
mod order_and_members;
pub(super) mod sent_grade;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::roles::RoleAnswer;
use crate::{enter, formulaires::StaffGrade, record_write, refused};
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use entities_team::staff_role::{ActiveModel, Column, Entity};
use form_shared::sent_columns::checked;
use guild_core::{access::InGuild, network::data_server_of};
use order_and_members::update;
use sent_grade::{Sent, changes_of, whole_number};

pub use order_and_members::reorder;

#[derive(Deserialize)]
pub struct GradeInPath {
    role_id: String,
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.staff_grade_not_found")
}

/// `POST /staff/roles`: `{ name, level, discordRoleId?, color?, hierarchyId?,
/// isResponsable?, clearanceLevelId? }`. The grade goes after all the others.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let name = sent.get("name").and_then(Value::as_str);
    let name = name.filter(|name| !name.is_empty());
    let (Some(name), Some(level)) = (name, sent.get("level").and_then(whole_number)) else {
        return Err(bad_request(StaffGrade::INCOMPLETE));
    };
    let sent = Sent(&sent);
    let grade = ActiveModel {
        name: Set(name.to_string()),
        level: Set(level),
        discord_role_id: sent.text("discordRoleId")?,
        color: sent.text("color")?,
        hierarchy_id: sent.pole(db, &data_id).await?,
        is_responsable: sent.switch("isResponsable")?,
        clearance_level_id: sent.clearance(db, &data_id).await?,
        ..Default::default()
    };
    insert(&engine, &member, data_id, grade).await
}

/// The same from the form of the page.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: StaffGrade,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    sent.for_new_grade();
    let form = checked(sent, request).await?;
    let mut grade = changes_of(db, &data_id, &form).await?;
    // The color comes later, from its edit.
    grade.color = NotSet;
    insert(engine, member, data_id, grade).await
}

/// Adds `grade` after all the others of the server.
async fn insert(
    engine: &AEngine,
    member: &InGuild,
    data_id: String,
    mut grade: ActiveModel,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let last = Entity::find()
        .select_only()
        .column_as(Column::SortOrder.max(), "last")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<Option<i32>>()
        .one(db)
        .await?
        .flatten();
    grade.sort_order = Set(last.unwrap_or(-1) + 1);
    grade.guild_id = Set(data_id);
    let grade = grade.insert(db).await.map_err(refused_by_rule)?;

    let details = format!("Nouveau rôle staff: {}", grade.name);
    record_write(engine, member, "Création rôle staff", &details).await;
    Ok((StatusCode::CREATED, Json(RoleAnswer::of(&grade))).into_response())
}

/// `PATCH /staff/roles/{role_id}`: only what is sent changes. A grade that goes
/// to another pole takes its members along.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GradeInPath { role_id }): Path<GradeInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let sent = Sent(&sent);
    let changes = ActiveModel {
        name: sent.name()?,
        level: sent.number("level")?,
        discord_role_id: sent.text("discordRoleId")?,
        color: sent.text("color")?,
        hierarchy_id: sent.pole(db, &data_id).await?,
        is_responsable: sent.switch("isResponsable")?,
        sort_order: sent.number("sortOrder")?,
        clearance_level_id: sent.clearance(db, &data_id).await?,
        ..Default::default()
    };
    update(&engine, &member, &data_id, role_id, changes).await
}

/// The same from the form of the page.
pub async fn change_sent(
    engine: &AEngine,
    member: &InGuild,
    role_id: String,
    mut sent: StaffGrade,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    sent.for_change(request);
    let form = checked(sent, request).await?;
    let changes = changes_of(db, &data_id, &form).await?;
    update(engine, member, &data_id, role_id, changes).await
}

/// `DELETE /staff/roles/{role_id}`. The places of the others keep their gap: the
/// order is the same.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(GradeInPath { role_id }): Path<GradeInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let name = search!(Entity => Id eq role_id.as_str(), GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Name)
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    Entity::delete_by_id(role_id.as_str())
        .exec(db)
        .await
        .map_err(refused_by_rule)?;

    let details = format!("Rôle staff supprimé: {name} ({role_id})");
    record_write(&engine, &member, "Suppression rôle staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
