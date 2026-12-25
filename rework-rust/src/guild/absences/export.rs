//! `GET /absences/export`: every absence of the staff, to take away, with the notes
//! of the managers for those who may read them.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{ABSENCES, Doing, Own, Sections, data_server, enter, rows, staff_by_id};
use base::common::web::response::Failure;
use entities_team::{staff_absence as absence, staff_manager_note as note, staff_member};
use guild_staff::team::manager_notes;

const DIRECTORY: &str = "staff_directory";

#[derive(Serialize)]
pub struct AbsencesAnswer {
    pub absences: Vec<Value>,
    pub notes: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let directory = Sections::of(db, &member, ABSENCES).await?.rights(DIRECTORY);
    let reads_notes =
        member.access.can_manage_settings() || directory.can_moderate || directory.can_configure;

    let data_id = data_server(db, &member.guild_id).await;
    let absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(absence::Column::StartDate)
        .all(db);
    let notes = async {
        if !reads_notes {
            return Ok(Vec::new());
        }
        note::Entity::find()
            .filter(note::Column::GuildId.eq(data_id.as_str()))
            .order_by_desc(note::Column::CreatedAt)
            .all(db)
            .await
    };
    let (absences, notes) = tokio::try_join!(absences, notes)?;

    let named = absences
        .iter()
        .map(|absence| absence.staff_user_id.as_str())
        .chain(
            notes
                .iter()
                .flat_map(|note| [note.staff_user_id.as_str(), note.author_user_id.as_str()]),
        );
    let staff = staff_by_id(db, named).await?;

    let absences: Vec<Value> = absences
        .iter()
        .map(|absence| {
            let away = staff.get(&absence.staff_user_id);
            let mut shown = rows::absence(absence);
            shown["staffMember"] = away
                .map(|member| {
                    let mut shown = names(member);
                    shown["grade"] = json!(member.grade);
                    shown
                })
                .into();
            shown
        })
        .collect();
    let notes: Vec<Value> = notes
        .iter()
        .map(|note| {
            let mut shown = manager_notes::note_as_json(note);
            shown["staffMember"] = staff.get(&note.staff_user_id).map(names).into();
            shown["author"] = staff.get(&note.author_user_id).map(names).into();
            shown
        })
        .collect();
    Ok(Json(AbsencesAnswer { absences, notes }).into_response())
}

fn names(member: &staff_member::Model) -> Value {
    json!({
        "userId": member.user_id,
        "username": member.username,
        "displayName": member.display_name,
    })
}
