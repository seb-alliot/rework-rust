//! `DELETE /api/dashboard/guilds/{guild_id}/billing/network/guilds/{target_guild_id}`:
//! takes a server out of the network. The main server removes any other; a
//! server that joined only removes itself. For the server's administrators.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::forget_data_server;
use crate::access::Own;
use base_bot::told::after_write::{self, tell_bot};
use base_web::response::Failure;
use entities_support::guild_network_member::{Column, Entity};

const PRIMARY: &str = "PRIMARY";

#[derive(Deserialize)]
pub struct ServerInPath {
    target_guild_id: String,
}

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ServerInPath { target_guild_id }): Path<ServerInPath>,
) -> Result<Response, Failure> {
    // The network sits under the billing but is a setting: who pays has no say.
    if !member.access.can_manage_settings() {
        let why = t("api.network_admins_only");
        return Ok((StatusCode::FORBIDDEN, why).into_response());
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();

    let (role, network_id): (String, String) = search!(Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([Column::Role, Column::NetworkId])
        .into_tuple()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.network_not_found"))?;
    let leads = role == PRIMARY;
    let removes_itself = target_guild_id == guild_id;
    if !leads && !removes_itself {
        return Err(refused(StatusCode::FORBIDDEN, "api.network_primary_only"));
    }
    if leads && removes_itself {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.network_primary_stays",
        ));
    }

    Entity::delete_many()
        .filter(Column::NetworkId.eq(network_id))
        .filter(Column::GuildId.eq(target_guild_id.as_str()))
        .exec(db)
        .await?;

    // Here and in the bot's memory, as its own route does.
    forget_data_server(&target_guild_id);
    tell_bot(&target_guild_id, after_write::NETWORK_SCOPE);
    Ok(Json(json!({ "ok": true })).into_response())
}
