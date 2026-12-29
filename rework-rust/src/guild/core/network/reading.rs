//! `GET /api/dashboard/guilds/{guild_id}/billing/network`: the network the server is in,
//! with the names Discord gives. For the server's administrators.
use runique::{prelude::*, translation::t};

use super::PRIMARY;
use crate::access::InGuild;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::{guild_network as network, guild_network_member as joined};

const ICON_SIZE: u16 = 64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    /// A server that joined shares the network's data without changing it.
    can_edit: bool,
    network: Option<Network>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Network {
    id: String,
    name: String,
    plan_key: String,
    max_guilds: i32,
    billing_status: String,
    members: Vec<Server>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    guild_id: String,
    /// Its identifier when Discord doesn't tell.
    name: String,
    icon_url: Option<String>,
    role: String,
    local_groups: Vec<String>,
    added_at: IsoDate,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    // The network sits under the billing but is a setting: who pays has no say.
    if !member.access.can_manage_settings() {
        let why = t("api.network_admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let own = search!(joined::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(own) = own else {
        let alone = Answer {
            can_edit: true,
            network: None,
        };
        return Ok(Json(alone).into_response());
    };
    let network_id = own.network_id.as_str();
    let (network, servers) = tokio::try_join!(
        network::Entity::find_by_id(network_id).one(db),
        search!(joined::Entity => NetworkId eq network_id, asc AddedAt).all(db),
    )?;
    let ids: Vec<&str> = servers
        .iter()
        .map(|server| server.guild_id.as_str())
        .collect();
    let mut known = identities::of_servers(&ids, ICON_SIZE).await;
    let members = servers
        .into_iter()
        .map(|server| {
            let (name, icon_url) = known
                .remove(&server.guild_id)
                .unwrap_or_else(|| (server.guild_id.clone(), None));
            Server {
                guild_id: server.guild_id,
                name,
                icon_url,
                role: server.role,
                local_groups: server.local_groups,
                added_at: IsoDate(server.added_at),
            }
        })
        .collect();
    let answer = Answer {
        can_edit: own.role == PRIMARY,
        network: network.map(|network| Network {
            id: network.id,
            name: network.name,
            plan_key: network.plan_key,
            max_guilds: network.max_guilds,
            billing_status: network.billing_status,
            members,
        }),
    };
    Ok(Json(answer).into_response())
}
