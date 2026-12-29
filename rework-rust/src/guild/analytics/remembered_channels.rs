//! The channels Discord has forgotten: their name, and who had opened a
//! temporary voice channel, which the bot writes down as they live.
use runique::{prelude::*, utils::aliases::ADb};

use base_discord::server_content::server::Server;
use entities_measures::guild_channel_record as record;
use guild_core::network::data_server;

/// What is remembered of the channels asked about, by their id.
pub(crate) async fn remembered(
    db: &ADb,
    guild_id: &str,
    channel_ids: Vec<&str>,
) -> Result<HashMap<String, record::Model>, DbErr> {
    if channel_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let data_id = data_server(db, guild_id).await;
    let records = search!(record::Entity => GuildId eq data_id, ChannelId in (channel_ids))
        .all(db)
        .await?;
    Ok(records
        .into_iter()
        .map(|record| (record.channel_id.clone(), record))
        .collect())
}

/// The names of `channel_ids`: the one Discord gives, else the one remembered.
/// A channel nobody remembers is missing.
pub(crate) async fn channel_names(
    db: &ADb,
    guild_id: &str,
    server: Option<&Server>,
    channel_ids: impl Iterator<Item = &str>,
) -> Result<HashMap<String, String>, DbErr> {
    let mut names = HashMap::new();
    let mut forgotten = Vec::new();
    for id in channel_ids {
        match server.and_then(|server| server.channel(id)) {
            Some(channel) => {
                names.insert(id.to_string(), channel.name.clone());
            }
            None => forgotten.push(id),
        }
    }
    for (id, record) in remembered(db, guild_id, forgotten).await? {
        names.insert(id, record.name);
    }
    Ok(names)
}
