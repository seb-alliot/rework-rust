//! `GET /wellbeing/profiles`: the people the cell keeps notes on, without the
//! notes. Reading one is the bot's: it warns when many are opened.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;

use crate::{Cell, UNREADABLE, check_session, listed};
use base::common::{
    security::secret_box::open_wellbeing, web::response::Failure, writing::format::iso_date,
};
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct ProfilesAnswer {
    pub profiles: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_session(&member)?;
    let cell = Cell::enter_as_team(db, member).await?;
    let profiles = profiles_of_others(&cell)
        .order_by_desc(profile::Column::UpdatedAt)
        .all(db);
    let (profiles, notes) = tokio::try_join!(profiles, notes(db, &cell))?;
    let profiles: Vec<_> = profiles
        .iter()
        .map(|profile| {
            let (count, next) = notes.get(&profile.id).copied().unwrap_or_default();
            let name = open_wellbeing(&profile.subject_name, &profile.guild_id);
            json!({
                "id": profile.id,
                "guildId": profile.guild_id,
                "subjectUserId": profile.subject_user_id,
                "subjectName": name.as_deref().unwrap_or(UNREADABLE),
                "subjectLeftAt": profile.subject_left_at.as_ref().map(iso_date),
                "tagIds": listed(&profile.tag_ids),
                "createdAt": iso_date(&profile.created_at),
                "updatedAt": iso_date(&profile.updated_at),
                "noteCount": count,
                "nextExpiry": next.as_ref().map(iso_date),
            })
        })
        .collect();
    Ok(Json(ProfilesAnswer {
        profiles: profiles.clone(),
    })
    .into_response())
}

/// The files of the server, but the member's own.
pub fn profiles_of_others(cell: &Cell) -> Select<profile::Entity> {
    profile::Entity::find()
        .filter(profile::Column::GuildId.eq(cell.guild_id()))
        .filter(profile::Column::SubjectUserId.ne(cell.user_id()))
}

/// For each file, how many notes it holds and when the first one is erased:
/// counted by the database, the notes stay there.
async fn notes(
    db: &ADb,
    cell: &Cell,
) -> Result<HashMap<String, (i64, Option<NaiveDateTime>)>, DbErr> {
    let files = profiles_of_others(cell)
        .select_only()
        .column(profile::Column::Id)
        .into_query();
    let rows: Vec<(String, i64, Option<NaiveDateTime>)> = note::Entity::find()
        .select_only()
        .column(note::Column::ProfileId)
        .column_as(note::Column::Id.count(), "notes")
        .column_as(note::Column::ExpiresAt.min(), "next_expiry")
        .filter(note::Column::ProfileId.in_subquery(files))
        .group_by(note::Column::ProfileId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, count, next)| (id, (count, next)))
        .collect())
}
