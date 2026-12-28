//! `GET /logs/settings`: how the logs look on Discord, and where each family
//! goes. Changing them stays with the bot: it checks the channels on Discord.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use crate::{LOGS, formulaires::FAMILIES};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_servers::guild::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections};

pub const FORMATS: [&str; 3] = ["default", "framed", "compact"];
/// How long the bot remembers the messages.
pub const MEMORY_HOURS: [i32; 5] = [1, 2, 6, 12, 24];
const USUAL_HOURS: i32 = 2;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationSettings {
    pub format: String,
    /// By family; one without a channel follows that of the server.
    pub category_channels: HashMap<String, String>,
    pub attachment_copy: bool,
    pub message_cache_hours: i32,
}

/// Whatever isn't expected is the usual value.
pub async fn saved(db: &ADb, guild_id: &str) -> Result<PublicationSettings, DbErr> {
    let row: Option<(String, Value, bool, i32)> = search!(Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([
            Column::LogFormat,
            Column::LogCategoryChannels,
            Column::LogAttachmentCopy,
            Column::LogMessageCacheHours,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let (format, channels, attachment_copy, hours) = row.unwrap_or_default();
    let is_known = FORMATS.contains(&format.as_str());
    let channel_of = |family: &&str| {
        let channel = channels.get(*family)?.as_str()?;
        is_discord_id(channel).then(|| ((*family).to_string(), channel.to_string()))
    };
    Ok(PublicationSettings {
        format: if is_known {
            format
        } else {
            FORMATS[0].to_string()
        },
        category_channels: FAMILIES.iter().filter_map(channel_of).collect(),
        attachment_copy,
        message_cache_hours: if MEMORY_HOURS.contains(&hours) {
            hours
        } else {
            USUAL_HOURS
        },
    })
}

/// Where the logs without a more precise channel go, and what they leave out.
pub struct Places {
    pub usual: Option<String>,
    pub ignored: Vec<String>,
}

pub async fn places(db: &ADb, guild_id: &str) -> Result<Places, DbErr> {
    let row: Option<(Option<String>, Option<Vec<String>>)> = search!(Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([Column::LogChannelId, Column::LogIgnoredChannelIds])
        .into_tuple()
        .one(db)
        .await?;
    let (usual, ignored) = row.unwrap_or_default();
    Ok(Places {
        usual: usual.filter(|channel| !channel.is_empty()),
        ignored: ignored.unwrap_or_default(),
    })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    Sections::to_see(&engine.db, &member, LOGS).await?;
    Ok(Json(saved(&engine.db, &member.guild_id).await?).into_response())
}
