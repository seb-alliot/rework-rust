//! The names of servers, those the bot left included.
use runique::{prelude::*, utils::aliases::ADb};

use entities_measures::{discord_asset_source as asset, discord_external_guild as external};
use guild_core::user::guilds;

/// The names of the servers `ids`: from Discord for those the bot is in, else
/// the last one the database kept. A server nobody knows is left out.
pub async fn names_of_servers(
    db: &ADb,
    ids: &HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    let mut names = HashMap::new();
    if ids.is_empty() {
        return Ok(names);
    }
    match guilds::of_bot().await {
        Ok(servers) => names.extend(
            servers
                .iter()
                .filter(|server| ids.contains(server.id.as_str()))
                .map(|server| (server.id.clone(), server.name.clone())),
        ),
        Err(error) => tracing::warn!(%error, "serveurs du bot illisibles"),
    }

    let missing = missing_in(&names, ids);
    if !missing.is_empty() {
        let kept: Vec<(String, String)> = external::Entity::find()
            .select_only()
            .columns([external::Column::GuildId, external::Column::Name])
            .filter(external::Column::GuildId.is_in(missing))
            .filter(external::Column::Name.ne(""))
            .into_tuple()
            .all(db)
            .await?;
        names.extend(kept);
    }
    let missing = missing_in(&names, ids);
    if !missing.is_empty() {
        let kept: Vec<(String, String)> = asset::Entity::find()
            .select_only()
            .columns([asset::Column::SourceGuildId, asset::Column::SourceGuildName])
            .filter(asset::Column::SourceGuildId.is_in(missing))
            .filter(asset::Column::SourceGuildName.is_not_null())
            .distinct()
            .into_tuple()
            .all(db)
            .await?;
        names.extend(kept);
    }
    Ok(names)
}

fn missing_in<'a>(names: &HashMap<String, String>, ids: &HashSet<&'a str>) -> Vec<&'a str> {
    ids.iter()
        .copied()
        .filter(|id| !names.contains_key(*id))
        .collect()
}
