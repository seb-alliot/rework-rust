//! `/staff/{staff_user_id}/clearances`: how far a member of the staff is
//! trusted, in general and in each pole.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{account_in, enter, refused, written};
use crate::{
    common::{request::JsonBody, response::Failure},
    entities::{staff_clearance_level as level, staff_hierarchy as pole, staff_member},
    guild::{access::InGuild, network::data_server},
};

#[derive(Deserialize)]
pub struct AccountInPath {
    staff_user_id: String,
}

/// `PATCH /staff/{staff_user_id}/clearances`: `{ generalClearanceId?,
/// poleClearances? }`. A level or a pole the server doesn't have is left out.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AccountInPath { staff_user_id }): Path<AccountInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let user_id = account_in(&staff_user_id)?;
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(staff) = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .filter(staff_member::Column::UserId.eq(user_id))
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    };
    let levels = level::Entity::find()
        .select_only()
        .columns([level::Column::Id, level::Column::Name])
        .filter(level::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, String)>()
        .all(db);
    let poles = pole::Entity::find()
        .select_only()
        .column(pole::Column::Id)
        .filter(pole::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<String>()
        .all(db);
    let (levels, poles) = tokio::try_join!(levels, poles)?;
    let level = |id: &str| levels.iter().find(|(known, _)| known == id);

    let general = match sent.get("generalClearanceId") {
        Some(sent) => sent.as_str(),
        None => staff.general_clearance_id.as_deref(),
    }
    .and_then(level);
    let by_pole = sent.get("poleClearances").unwrap_or(&staff.pole_clearances);
    let by_pole: Map<String, Value> = by_pole
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(pole, given)| {
            poles.contains(pole) && given.as_str().is_some_and(|id| level(id).is_some())
        })
        .map(|(pole, given)| (pole.clone(), given.clone()))
        .collect();

    let changed = staff_member::ActiveModel {
        id: Set(staff.id.clone()),
        general_clearance_id: Set(general.map(|(id, _)| id.clone())),
        pole_clearances: Set(Value::Object(by_pole)),
        ..Default::default()
    }
    .update(db)
    .await?;

    let name = general.map_or("aucun", |(_, name)| name.as_str());
    let details = format!("Membre {user_id} · Général {name}");
    let action = "Mise à jour habilitations staff";
    written(&engine, &member, action, &details).await;
    Ok(Json(json!({ "member": {
        "id": changed.id,
        "userId": changed.user_id,
        "generalClearanceId": changed.general_clearance_id,
        "poleClearances": changed.pole_clearances,
    } }))
    .into_response())
}
