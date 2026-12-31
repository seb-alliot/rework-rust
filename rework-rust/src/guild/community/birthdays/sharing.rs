//! The servers that share their members' dates: those of a network keep them together,
//! while each one celebrates in its own way.
use runique::prelude::*;

use entities_support::guild_network_member::{Column, Entity};

const PRIMARY: &str = "PRIMARY";

/// For each of `data_ids`, the servers whose dates it holds, itself first.
pub async fn servers_sharing(
    db: &ADb,
    data_ids: &[&str],
) -> Result<HashMap<String, Vec<String>>, DbErr> {
    let alone = |id: &&str| ((*id).to_string(), vec![(*id).to_string()]);
    let mut sharing: HashMap<String, Vec<String>> = data_ids.iter().map(alone).collect();
    if data_ids.is_empty() {
        return Ok(sharing);
    }
    let mains: HashMap<String, String> = search!(Entity => GuildId in (data_ids), Role eq PRIMARY)
        .into_select()
        .select_only()
        .columns([Column::NetworkId, Column::GuildId])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    if mains.is_empty() {
        return Ok(sharing);
    }
    let networks: Vec<&str> = mains.keys().map(String::as_str).collect();
    let joined = search!(Entity => NetworkId in (networks), Role ne PRIMARY)
        .into_select()
        .select_only()
        .columns([Column::NetworkId, Column::GuildId])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    for (network_id, guild_id) in joined {
        let main = mains.get(&network_id);
        if let Some(servers) = main.and_then(|main| sharing.get_mut(main))
            && !servers.contains(&guild_id)
        {
            servers.push(guild_id);
        }
    }
    Ok(sharing)
}

/// The servers whose dates `data_id` holds, itself first.
pub async fn servers_of(db: &ADb, data_id: &str) -> Result<Vec<String>, DbErr> {
    let mut sharing = servers_sharing(db, &[data_id]).await?;
    Ok(sharing
        .remove(data_id)
        .unwrap_or_else(|| vec![data_id.to_string()]))
}
