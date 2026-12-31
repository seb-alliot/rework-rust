//! `/wellbeing/profiles/{subject_user_id}/tags` and `/notes`: what the cell
//! writes on a person. Never on oneself, and each note has its last day.
mod person_notes;

use runique::{
    aliases::ADb,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, DerivePartialModel},
};

use crate::{Cell, formulaires::ProfileTags, setup::customization::tags_of};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::{is_discord_id, strings_in};
use entities_support::wellbeing_profile as profile;
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};

pub(super) use person_notes::{SHORT_MONTHS, ShownPersonNote};
pub use person_notes::{add_note, add_note_sent, extend_note, extend_note_sent, remove_note};

#[derive(Deserialize)]
pub struct PersonInPath {
    pub(super) subject_user_id: String,
}

fn no_profile() -> Failure {
    Failure::unknown("api.wellbeing_profile_not_found")
}

/// The cell, for someone of the team writing about someone else.
pub(super) async fn enter(db: &ADb, member: InGuild, subject_id: &str) -> Result<Cell, Failure> {
    let cell = Cell::enter_as_team(db, member).await?;
    if !is_discord_id(subject_id) {
        return Err(no_profile());
    }
    if subject_id == cell.user_id() {
        return Err(Failure::because(
            StatusCode::FORBIDDEN,
            "api.wellbeing_profile_own",
        ));
    }
    Ok(cell)
}

/// The file of someone, without their name.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "profile::Entity")]
struct PersonFile {
    id: String,
    subject_left_at: Option<NaiveDateTime>,
}

async fn profile_of<C: ConnectionTrait>(
    db: &C,
    cell: &Cell,
    subject_id: &str,
) -> Result<PersonFile, Failure> {
    search!(profile::Entity => GuildId eq cell.guild_id(), SubjectUserId eq subject_id)
        .into_select()
        .into_partial_model::<PersonFile>()
        .one(db)
        .await?
        .ok_or_else(no_profile)
}

fn context(profile_id: &str) -> String {
    format!("profile:{profile_id}")
}

/// `PUT /wellbeing/profiles/{subject_user_id}/tags`: `{ tagIds }`, those of the
/// cell alone.
pub async fn write_tags(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PersonInPath { subject_user_id }): Path<PersonInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member, &subject_user_id).await?;
    let person = profile_of(db, &cell, &subject_user_id).await?;

    let picked = strings_in(sent.get("tagIds").unwrap_or(&Value::Null));
    let picked: Vec<String> = picked.map(str::to_owned).collect();
    tag(db, &cell, person, picked).await
}

/// The same from the form of the page.
pub async fn write_tags_sent(
    engine: &AEngine,
    member: &InGuild,
    subject_id: &str,
    sent: ProfileTags,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = enter(db, member.clone(), subject_id).await?;
    let person = profile_of(db, &cell, subject_id).await?;
    let picked = checked(sent, request).await?.tag_ids();
    tag(db, &cell, person, picked).await
}

async fn tag(
    db: &ADb,
    cell: &Cell,
    person: PersonFile,
    picked: Vec<String>,
) -> Result<Response, Failure> {
    let known = tags_of(cell.config.as_ref());
    let mut tags: Vec<String> = Vec::new();
    for id in picked {
        if known.iter().any(|tag| tag.id == id) && !tags.contains(&id) {
            tags.push(id);
        }
    }
    let answer = Json(json!({ "tagIds": tags })).into_response();
    let tagged = profile::ActiveModel {
        id: Unchanged(person.id),
        tag_ids: Set(Some(tags)),
        ..Default::default()
    };
    tagged.update(db).await?;
    Ok(answer)
}
