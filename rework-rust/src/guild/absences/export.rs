//! `GET /absences/export`: every absence of the staff, to take away, with the notes
//! of the managers for those who may read them.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::{
    Doing, Own, data_server, enter,
    named_staff::{Named, named_staff},
};
use base_web::response::Failure;
use entities_team::{staff_absence as absence, staff_manager_note as note};
use guild_core::staff_rows::Absence;
use guild_staff::team::manager_notes::ManagerNote;

const DIRECTORY: &str = "staff_directory";

#[derive(Serialize)]
pub struct AbsencesAnswer<'a> {
    pub absences: Vec<ExportedAbsence<'a>>,
    pub notes: Vec<ExportedNote<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedAbsence<'a> {
    #[serde(flatten)]
    absence: Absence<'a>,
    staff_member: Option<Graded<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedNote<'a> {
    #[serde(flatten)]
    note: ManagerNote<'a>,
    staff_member: Option<Names<'a>>,
    author: Option<Names<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Names<'a> {
    user_id: &'a str,
    username: Option<&'a str>,
    display_name: Option<&'a str>,
}

impl<'a> From<&'a Named> for Names<'a> {
    fn from(member: &'a Named) -> Self {
        Self {
            user_id: &member.user_id,
            username: member.username.as_deref(),
            display_name: member.display_name.as_deref(),
        }
    }
}

#[derive(Serialize)]
struct Graded<'a> {
    #[serde(flatten)]
    names: Names<'a>,
    grade: &'a str,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = enter(db, &member, Doing::Reading).await?;
    let directory = sections.rights(DIRECTORY);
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
        )
        .collect();
    let staff = named_staff(db, named).await?;

    let absences = absences
        .iter()
        .map(|absence| ExportedAbsence {
            absence: absence.into(),
            staff_member: staff.get(&absence.staff_user_id).map(|member| Graded {
                names: member.into(),
                grade: &member.grade,
            }),
        })
        .collect();
    let notes = notes
        .iter()
        .map(|note| ExportedNote {
            note: note.into(),
            staff_member: staff.get(&note.staff_user_id).map(Names::from),
            author: staff.get(&note.author_user_id).map(Names::from),
        })
        .collect();
    Ok(Json(AbsencesAnswer { absences, notes }).into_response())
}
