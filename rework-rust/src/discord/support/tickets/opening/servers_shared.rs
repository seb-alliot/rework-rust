//! The servers a member may ask for a ticket in private: those they share with the bot, where
//! the tickets are on.
use runique::{prelude::*, tokio::task::JoinSet};

use crate::TICKETS;
use base_discord::{Refusal, server_content::server};
use base_writing::format::name_sort_key;
use discord_shared::{
    checks::failures::Failed,
    server::servers::{is_served_here, runs},
};
use entities_servers::member_profile as profile;
use entities_support::guild_network_member as joined;

pub struct Shared {
    pub id: String,
    pub name: String,
    pub members: i64,
}

/// By name. The database says where the member may be, and Discord whether they still are.
// Bot: the members its process held in memory: one it hadn't seen yet found no server.
pub async fn shared_with(engine: &AEngine, user_id: &str) -> Result<Vec<Shared>, Failed> {
    let mut looks = JoinSet::new();
    for guild_id in may_be_in(&engine.db, user_id).await? {
        let (engine, user_id) = (engine.clone(), user_id.to_string());
        looks.spawn(async move { shared(&engine, guild_id, &user_id).await });
    }
    let mut servers = Vec::new();
    while let Some(looked) = looks.join_next().await {
        match looked {
            Ok(Ok(server)) => servers.extend(server),
            Ok(Err(why)) => tracing::warn!(%why, "serveur d'un membre non lu"),
            Err(error) => tracing::warn!(%error, "serveur d'un membre non lu"),
        }
    }
    servers.sort_by_cached_key(|server| name_sort_key(&server.name));
    Ok(servers)
}

/// A profile is kept on the main server of a network, whichever of its servers the member is
/// in: all those of the network may be theirs.
async fn may_be_in(db: &ADb, user_id: &str) -> Result<HashSet<String>, DbErr> {
    let known: Vec<String> = search!(profile::Entity => UserId eq user_id, GuildLeftAt isnull)
        .into_select()
        .select_only()
        .column(profile::Column::GuildId)
        .into_tuple()
        .all(db)
        .await?;
    let mains = known.iter().map(String::as_str);
    let networks: Vec<String> = joined::Entity::find()
        .select_only()
        .column(joined::Column::NetworkId)
        .filter(joined::Column::GuildId.is_in(mains))
        .into_tuple()
        .all(db)
        .await?;
    let networks = networks.iter().map(String::as_str);
    let others: Vec<String> = joined::Entity::find()
        .select_only()
        .column(joined::Column::GuildId)
        .filter(joined::Column::NetworkId.is_in(networks))
        .into_tuple()
        .all(db)
        .await?;
    Ok(known.into_iter().chain(others).collect())
}

/// The server, `None` when no ticket can be asked for there.
async fn shared(
    engine: &AEngine,
    guild_id: String,
    user_id: &str,
) -> Result<Option<Shared>, Failed> {
    if !is_served_here(&guild_id) || !runs(engine, &guild_id, TICKETS).await? {
        return Ok(None);
    }
    let known = server::server(&guild_id).await.map_err(Refusal::from)?;
    let Some(server) = (*known).as_ref() else {
        return Ok(None);
    };
    if !is_member(&guild_id, user_id).await? {
        return Ok(None);
    }
    Ok(Some(Shared {
        name: server.name.clone(),
        members: server.member_count.unwrap_or_default(),
        id: guild_id,
    }))
}

pub async fn is_member(guild_id: &str, user_id: &str) -> Result<bool, Failed> {
    let member = server::member(guild_id, user_id).await;
    Ok(member.map_err(Refusal::from)?.is_some())
}
