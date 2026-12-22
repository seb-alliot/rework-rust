//! `GET /raid-protection/jail/members`: the members the server keeps apart,
//! the latest first.
//!
//! Setting the jail up stays with the bot: it creates the role and hides the
//! channels on Discord.
use runique::prelude::*;
use serde_json::{Value, json};

use super::{Doing, enter};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::member_jail as jail,
    guild::{access::Own, network::data_server},
};

/// The page shows the latest only.
const MOST_MEMBERS: u64 = 200;

pub async fn read_members(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let jails = jail::Entity::find()
        .filter(jail::Column::GuildId.eq(data_id))
        .order_by_desc(jail::Column::CreatedAt)
        .limit(MOST_MEMBERS)
        .all(db)
        .await?;
    let jails: Vec<Value> = jails.iter().map(shown).collect();
    Ok(Json(json!({ "jails": jails })).into_response())
}

fn shown(jail: &jail::Model) -> Value {
    json!({
        "guildId": jail.guild_id,
        "userId": jail.user_id,
        "sanctionId": jail.sanction_id,
        "source": jail.source,
        "roleIds": jail.role_ids.as_deref().unwrap_or_default(),
        "reason": jail.reason,
        "releaseAt": jail.release_at.as_ref().map(iso_date),
        "createdAt": iso_date(&jail.created_at),
    })
}
