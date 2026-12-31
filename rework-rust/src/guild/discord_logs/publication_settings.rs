//! `GET /logs/settings`: how the logs look on Discord, and where each family
//! goes.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    sea_orm::DerivePartialModel,
};

use crate::{LOGS, formulaires::FAMILIES};
use base_database::server_part::ServerPart;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_servers::guild::Entity;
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

/// What a server chose for its journals, in its own row.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Chosen {
    log_format: String,
    log_category_channels: Value,
    log_attachment_copy: bool,
    log_message_cache_hours: i32,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct ChosenPlaces {
    log_channel_id: Option<String>,
    log_ignored_channel_ids: Option<Vec<String>>,
}

/// All of it, with the language the bot speaks there.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(crate) struct ChosenByServer {
    #[sea_orm(nested)]
    settings: Chosen,
    #[sea_orm(nested)]
    places: ChosenPlaces,
    language: Option<String>,
}

impl ChosenByServer {
    pub fn read(self) -> (PublicationSettings, Places, Option<String>) {
        (self.settings.into(), self.places.into(), self.language)
    }
}

/// What a server that chose nothing follows.
impl Default for PublicationSettings {
    fn default() -> Self {
        Self {
            format: FORMATS[0].to_string(),
            category_channels: HashMap::new(),
            attachment_copy: false,
            message_cache_hours: USUAL_HOURS,
        }
    }
}

/// Whatever isn't expected is the usual value.
impl From<Chosen> for PublicationSettings {
    fn from(chosen: Chosen) -> Self {
        let usual = Self::default();
        let channel_of = |family: &&str| {
            let channel = chosen.log_category_channels.get(*family)?.as_str()?;
            is_discord_id(channel).then(|| ((*family).to_string(), channel.to_string()))
        };
        let hours = chosen.log_message_cache_hours;
        Self {
            category_channels: FAMILIES.iter().filter_map(channel_of).collect(),
            format: if FORMATS.contains(&chosen.log_format.as_str()) {
                chosen.log_format
            } else {
                usual.format
            },
            attachment_copy: chosen.log_attachment_copy,
            message_cache_hours: if MEMORY_HOURS.contains(&hours) {
                hours
            } else {
                usual.message_cache_hours
            },
        }
    }
}

pub async fn saved(db: &ADb, guild_id: &str) -> Result<PublicationSettings, DbErr> {
    let chosen = Chosen::of_server(db, guild_id).await?;
    Ok(chosen.map(PublicationSettings::from).unwrap_or_default())
}

/// Where the logs without a more precise channel go, and what they leave out.
#[derive(Default)]
pub struct Places {
    pub usual: Option<String>,
    pub ignored: Vec<String>,
}

impl From<ChosenPlaces> for Places {
    fn from(chosen: ChosenPlaces) -> Self {
        let usual = chosen.log_channel_id;
        Self {
            usual: usual.filter(|channel| !channel.is_empty()),
            ignored: chosen.log_ignored_channel_ids.unwrap_or_default(),
        }
    }
}

pub async fn places(db: &ADb, guild_id: &str) -> Result<Places, DbErr> {
    let chosen = ChosenPlaces::of_server(db, guild_id).await?;
    Ok(chosen.map(Places::from).unwrap_or_default())
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    Sections::to_see(&engine.db, &member, LOGS).await?;
    Ok(Json(saved(&engine.db, &member.guild_id).await?).into_response())
}
