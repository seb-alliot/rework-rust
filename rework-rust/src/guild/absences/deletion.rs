//! `DELETE /absences/{absence_id}`: by who declared it, an administrator or a
//! role given "Delete" on the section.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{ABSENCES, note, told};
use base_web::response::Failure;
use entities_team::{staff_absence as absence, staff_member};
use guild_core::{access::Own, features::sections::Sections, network::data_server};

#[derive(Deserialize)]
pub struct AbsenceInPath {
    absence_id: String,
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AbsenceInPath { absence_id }): Path<AbsenceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, ABSENCES).await?.rights(ABSENCES);
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let data_id = data_server(db, &member.guild_id).await;
    let away = absence::Entity::find_by_id(absence_id.as_str())
        .select_only()
        .column(absence::Column::StaffUserId)
        .filter(absence::Column::GuildId.eq(data_id))
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.absence_not_found"))?;
    if !member.access.can_manage_settings() && !rights.can_delete {
        let own = staff_member::Entity::find_by_id(away)
            .filter(staff_member::Column::UserId.eq(member.session.user_id.as_str()))
            .count(db)
            .await?;
        if own == 0 {
            return Err(refused(StatusCode::FORBIDDEN, "api.absence_not_yours"));
        }
    }
    absence::Entity::delete_by_id(absence_id.as_str())
        .exec(db)
        .await?;

    let details = format!("Absence {absence_id} supprimée");
    note(db, &member, "Suppression absence", &details).await;
    told(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
