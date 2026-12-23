//! `/api/dashboard/guilds/{guild_id}/api-keys`: the keys a member of the
//! staff made to reach the server from outside.
//!
//! Making and revoking a key stay with the bot.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::Condition;

use crate::{
    common::{format::iso_date, response::Failure},
    entities::{api_key, staff_member},
    guild::{access::InGuild, network::data_server},
};

/// `GET /api-keys`: the member's own keys still in use, none for someone who
/// isn't in the staff.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let user_id = member.session.user_id.as_str();
    let staff_id = staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(
            Condition::any()
                .add(staff_member::Column::Id.eq(user_id))
                .add(staff_member::Column::UserId.eq(user_id)),
        )
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await?;
    let Some(staff_id) = staff_id else {
        return Ok(Json(json!({ "keys": [] })).into_response());
    };
    // The keys stay with the server they were made on, even inside a network.
    let keys = api_key::Entity::find()
        .filter(api_key::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(api_key::Column::IsActive.eq(true))
        .filter(api_key::Column::CreatedByUserId.eq(staff_id))
        .all(db)
        .await?;
    let keys: Vec<Value> = keys.iter().map(shown).collect();
    Ok(Json(json!({ "keys": keys })).into_response())
}

/// A key without its hash: only the ends the member recognises it by.
fn shown(key: &api_key::Model) -> Value {
    json!({
        "id": key.id,
        "displayKey": key.display_key,
        "name": key.name,
        "permissions": key.permissions.as_deref().unwrap_or_default(),
        "isActive": key.is_active,
        "lastUsedAt": key.last_used_at.as_ref().map(iso_date),
        "createdAt": iso_date(&key.created_at),
    })
}
