//! The channels Discord has forgotten: their name, and who had opened a
//! temporary voice channel, which the bot writes down as they live. Those deleted
//! before it did have their name in their transcripts.
// Bot: channelRegistryService.ts.
use runique::prelude::*;

use base_discord::server_content::server::Server;
use entities_measures::guild_channel_record as record;
use entities_support::transcript;
use guild_core::network::{data_server, data_server_of};

/// The transcripts written in a channel itself.
pub(crate) const OF_CHANNELS: [&str; 2] = ["ticket", "messages"];

/// What is known of a channel, forgotten or not.
#[derive(Default)]
pub(crate) struct Remembered {
    pub name: String,
    pub parent_name: Option<String>,
    pub is_temp_voice: bool,
    pub owner_id: Option<String>,
    pub owner_name: Option<String>,
}

/// What is remembered of the channels asked about, by their id.
pub(crate) async fn remembered(
    db: &ADb,
    guild_id: &str,
    channel_ids: Vec<&str>,
) -> Result<HashMap<String, Remembered>, DbErr> {
    if channel_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let data_id = data_server(db, guild_id).await;
    let records = search!(record::Entity => GuildId eq data_id, ChannelId in (channel_ids.clone()))
        .all(db)
        .await?;
    let mut known: HashMap<String, Remembered> = records
        .into_iter()
        .map(|record| {
            let remembered = Remembered {
                name: record.name,
                parent_name: record.parent_name,
                is_temp_voice: record.is_temp_voice,
                owner_id: record.owner_id,
                owner_name: record.owner_name,
            };
            (record.channel_id, remembered)
        })
        .collect();

    let unknown: Vec<&str> = channel_ids
        .into_iter()
        .filter(|id| !known.contains_key(*id))
        .collect();
    if unknown.is_empty() {
        return Ok(known);
    }
    let transcript_data_id = data_server_of(db, guild_id, transcript::Entity).await;
    // The oldest first: the last name a channel had replaces the others.
    let named: Vec<(String, String)> = transcript::Entity::find()
        .select_only()
        .columns([
            transcript::Column::ChannelId,
            transcript::Column::ChannelName,
        ])
        .filter(transcript::Column::GuildId.eq(transcript_data_id))
        .filter(transcript::Column::ChannelId.is_in(unknown))
        .filter(transcript::Column::Kind.is_in(OF_CHANNELS))
        .group_by(transcript::Column::ChannelId)
        .group_by(transcript::Column::ChannelName)
        .order_by_asc(transcript::Column::CreatedAt.max())
        .into_tuple()
        .all(db)
        .await?;
    known.extend(named.into_iter().map(|(id, name)| {
        let remembered = Remembered {
            name,
            ..Remembered::default()
        };
        (id, remembered)
    }));
    Ok(known)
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
