//! `DELETE /absences/{absence_id}`: by who declared it, an administrator or a
//! role given "Delete" on the section.

use runique::prelude::*;

use super::{ABSENCES, note, told};
use base_web::response::{Failure, done};
use entities_team::{staff_absence as absence, staff_member};
use guild_core::{access::Own, features::sections::Sections, network::data_server};

#[derive(Deserialize)]
pub struct AbsenceInPath {
    pub absence_id: String,
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AbsenceInPath { absence_id }): Path<AbsenceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, ABSENCES).await?.rights(ABSENCES);
    let refused = |status, why: &str| Failure::because(status, why);
    let data_id = data_server(db, &member.guild_id).await;
    let away = search!(absence::Entity => Id eq absence_id.as_str(), GuildId eq data_id)
        .into_select()
        .select_only()
        .column(absence::Column::StaffUserId)
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.absence_not_found"))?;
    if !member.access.can_manage_settings() && !rights.can_delete {
        let own = search!(staff_member::Entity =>
            Id eq away, UserId eq member.session.user_id.as_str())
        .count(db)
        .await?;
        if own == 0 {
            return Err(refused(StatusCode::FORBIDDEN, "api.absence_not_yours"));
        }
    }
    erase(&engine, &member.guild_id, &absence_id).await?;

    let details = format!("Absence {absence_id} supprimée");
    note(db, &member, "Suppression absence", &details).await;
    Ok(done())
}

/// Whether there was such an absence on the server.
pub async fn erase(engine: &AEngine, guild_id: &str, absence_id: &str) -> Result<bool, DbErr> {
    let db = &engine.db;
    let erased = absence::Entity::delete_by_id(absence_id)
        .filter(absence::Column::GuildId.eq(data_server(db, guild_id).await))
        .exec(db)
        .await?;
    told(engine, guild_id).await;
    Ok(erased.rows_affected > 0)
}
