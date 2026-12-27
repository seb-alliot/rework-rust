//! `GET /wellbeing/profiles`: the people the cell keeps notes on, without the
//! notes. Reading one is the bot's: it warns when many are opened.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::QueryTrait;

use crate::{Cell, check_session, listed, readable_text};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct ProfilesAnswer<'a> {
    pub profiles: Vec<ListedProfile<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedProfile<'a> {
    id: &'a str,
    guild_id: &'a str,
    subject_user_id: &'a str,
    subject_name: String,
    subject_left_at: Option<IsoDate>,
    tag_ids: &'a [String],
    created_at: IsoDate,
    updated_at: IsoDate,
    note_count: i64,
    next_expiry: Option<IsoDate>,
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
    let profiles = profiles
        .iter()
        .map(|profile| {
            let (count, next) = notes.get(&profile.id).copied().unwrap_or_default();
            ListedProfile {
                id: &profile.id,
                guild_id: &profile.guild_id,
                subject_user_id: &profile.subject_user_id,
                subject_name: readable_text(&profile.subject_name, &profile.guild_id),
                subject_left_at: profile.subject_left_at.map(IsoDate),
                tag_ids: listed(&profile.tag_ids),
                created_at: IsoDate(profile.created_at),
                updated_at: IsoDate(profile.updated_at),
                note_count: count,
                next_expiry: next.map(IsoDate),
            }
        })
        .collect();
    Ok(Json(ProfilesAnswer { profiles }).into_response())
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
