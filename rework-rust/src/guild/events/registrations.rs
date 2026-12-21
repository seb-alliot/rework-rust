//! `DELETE /events/{event_id}/registrations/{user_id}`: takes a member off an
//! event they registered to.
use runique::prelude::*;
use serde_json::json;

use super::kind_of;
use crate::{
    bot::live_updates::{self, tell_pages},
    common::response::Failure,
    entities::custom_event_registration::{Column, Entity},
    guild::access::InGuild,
};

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

    tell_pages(&member.guild_id, live_updates::EVENTS);
    Ok(Json(json!({ "ok": true })).into_response())
}
