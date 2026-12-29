//! The servers offered in a member's own space (`/me`): those where the module
//! runs and that the member is still in. The identifier comes from an address or
//! from the database: it proves nothing.
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};

use crate::public_page::runs;
use base_discord::{DiscordError, server_content::server};
use base_discord_people::identities::still_icon_of;
use base_web::custom_domain::is_closed_here;
use base_writing::{format::is_discord_id, name_order::place_of};

const ICON: u16 = 64;
/// The servers asked at the same time: one answered, the next is asked.
const CONCURRENCY: usize = 8;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferedServer {
    pub guild_id: String,
    pub guild_name: String,
    pub guild_icon_url: Option<String>,
}

/// The server `guild_id`; `None` when it isn't offered to the member for `module`.
pub async fn offered(
    db: &ADb,
    user_id: &str,
    guild_id: &str,
    module: &str,
) -> Result<Option<OfferedServer>, DbErr> {
    if !is_discord_id(guild_id)
        || is_closed_here(guild_id, false)
        || !runs(db, guild_id, module).await?
    {
        return Ok(None);
    }
    Ok(joined(user_id, guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "serveur illisible pour l'espace d'un membre");
        None
    }))
}

async fn joined(user_id: &str, guild_id: &str) -> Result<Option<OfferedServer>, DiscordError> {
    if server::member(guild_id, user_id).await?.is_none() {
        return Ok(None);
    }
    let server = server::server(guild_id).await?;
    Ok((*server).as_ref().map(|server| OfferedServer {
        guild_id: guild_id.to_string(),
        guild_name: server.name.clone(),
        guild_icon_url: still_icon_of(server, ICON, "png"),
    }))
}

/// Those of `guild_ids` offered to the member for `module`, by name.
pub async fn offered_among(
    engine: &AEngine,
    user_id: &str,
    guild_ids: Vec<String>,
    module: &'static str,
) -> Result<Vec<OfferedServer>, DbErr> {
    let user_id: Arc<str> = Arc::from(user_id);
    // Decided here: a task on the side doesn't know the domain visited.
    let mut to_ask = guild_ids
        .into_iter()
        .filter(|id| !is_closed_here(id, false));
    let mut answers = JoinSet::new();
    let mut servers = Vec::new();
    loop {
        while answers.len() < CONCURRENCY
            && let Some(guild_id) = to_ask.next()
        {
            let (engine, user_id) = (engine.clone(), Arc::clone(&user_id));
            answers.spawn(async move { offered(&engine.db, &user_id, &guild_id, module).await });
        }
        match answers.join_next().await {
            None => break,
            Some(Ok(server)) => servers.extend(server?),
            Some(Err(error)) => tracing::warn!(%error, "serveur d'un membre non lu"),
        }
    }
    servers.sort_by_cached_key(|server| place_of(&server.guild_name));
    Ok(servers)
}
