//! The jail of a server: whether it has one, and with
//! `GET /raid-protection/jail/members` the members kept there, the latest
//! first.
//!
//! Setting the jail up stays with the bot: it creates the role and hides the
//! channels on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Doing, enter};
use crate::{
    common::{db::read_column, format::iso_date, response::Failure},
    discord::server,
    entities::{member_jail as jail, raid_protection_config as settings},
    guild::{access::Own, network::data_server},
};

/// The page shows the latest only.
const MOST_MEMBERS: u64 = 200;

/// Whether the server has a jail: its role is chosen and still exists. Without
/// Discord there is none, as for the bot.
pub async fn is_set_up(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let role_id: Option<Option<String>> = read_column::<settings::Entity, _>(
        db,
        settings::Column::JailRoleId,
        (settings::Column::GuildId, guild_id),
    )
    .await?;
    let Some(role_id) = role_id.flatten().filter(|id| !id.is_empty()) else {
        return Ok(false);
    };
    let server = server::server(guild_id)
        .await
        .inspect_err(|error| tracing::warn!(%error, guild_id, "rôle de la prison non vérifié"));
    Ok(server.is_ok_and(|server| {
        (*server)
            .as_ref()
            .is_some_and(|server| server.roles.iter().any(|role| role.id == role_id))
    }))
}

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
