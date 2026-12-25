//! `GET /events/{event_id}/registrations` and
//! `DELETE /events/{event_id}/registrations/{user_id}`: who signed up to an
//! event, and taking one of them off.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{EventInPath, kind_of};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::whole_row::whole_row;
use base_discord_people::identities::{name_and_picture, of_members, once_each};
use base_web::response::Failure;
use entities_community_life::custom_event_registration::{Column, Entity};
use guild_core::access::InGuild;

const PICTURE: u16 = 256;

#[derive(Serialize)]
pub struct RegistrationsAnswer {
    pub registrations: Vec<Value>,
}

/// The first to sign up first, each with their name and picture of today, and
/// those of their team.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    kind_of(db, &member, &event_id).await?;
    let registrations = Entity::find()
        .filter(Column::EventId.eq(event_id))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;

    let everyone = registrations.iter().flat_map(|registration| {
        let team = registration.team_member_ids.iter().flatten();
        std::iter::once(&registration.user_id).chain(team)
    });
    let everyone = once_each(everyone.map(String::as_str));
    let who = of_members(db, &member.guild_id, &everyone, PICTURE).await?;

    let registrations: Vec<Value> = registrations
        .iter()
        .map(|registration| {
            let (name, picture) = name_and_picture(&who, &registration.user_id);
            let team = registration.team_member_ids.iter().flatten();
            let team: Vec<_> = team
                .map(|id| json!({ "id": id, "name": name_and_picture(&who, id).0.unwrap_or(id) }))
                .collect();
            let mut shown = whole_row(registration);
            shown["username"] = json!(name.or(registration.username.as_deref()));
            shown["avatarUrl"] = json!(picture);
            shown["teamMembers"] = json!(team);
            shown
        })
        .collect();
    Ok(Json(RegistrationsAnswer { registrations }).into_response())
}

#[derive(Deserialize)]
pub struct RegistrationInPath {
    event_id: String,
    user_id: String,
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RegistrationInPath { event_id, user_id }): Path<RegistrationInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    kind_of(db, &member, &event_id).await?;

    Entity::delete_many()
        .filter(Column::EventId.eq(event_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::EVENTS);
    Ok(Json(json!({ "ok": true })).into_response())
}
