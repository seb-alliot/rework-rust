//! What the server chose for the whole bot, read in the database where
//! `guild::{settings,language,timezone}` write it.
use runique::prelude::*;

use entities_servers::guild;
use guild_core::{language, timezone};

pub struct SavedSettings {
    pub log_channel: Option<String>,
    pub regulation_channel: Option<String>,
    pub meeting_channel: Option<String>,
    pub meeting_voice_channel: Option<String>,
    pub digest_channel: Option<String>,
    pub public_channel: Option<String>,
    pub config_channel: Option<String>,
    pub news_channel: Option<String>,
    pub moderator_role: Option<String>,
    pub staff_role: Option<String>,
    pub trial_staff_role: Option<String>,
    pub shows_github_releases: bool,
    pub shares_sanctions: bool,
    /// `None` when the bot follows the language of the Discord server.
    pub language: Option<String>,
    /// That language, if the bot speaks it.
    pub discord_language: Option<&'static str>,
    pub timezone: String,
    pub timezones: Vec<String>,
}

/// `None` for a server the database doesn't know.
pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<SavedSettings>, DbErr> {
    let Some(guild) = search!(guild::Entity => Id eq guild_id)
        .first(&engine.db)
        .await?
    else {
        return Ok(None);
    };
    let chosen = |id: Option<String>| id.filter(|id| !id.is_empty());
    let timezone = timezone::current(&guild.timezone);
    Ok(Some(SavedSettings {
        log_channel: chosen(guild.log_channel_id),
        regulation_channel: chosen(guild.regulation_channel_id),
        meeting_channel: chosen(guild.meeting_announcement_channel_id),
        meeting_voice_channel: chosen(guild.meeting_voice_channel_id),
        digest_channel: chosen(guild.digest_channel_id),
        public_channel: chosen(guild.public_channel_id),
        config_channel: chosen(guild.config_channel_id),
        news_channel: chosen(guild.news_channel_id),
        moderator_role: chosen(guild.moderator_role_id),
        staff_role: chosen(guild.base_staff_role_id),
        trial_staff_role: chosen(guild.test_staff_role_id),
        shows_github_releases: guild.github_releases_enabled,
        shares_sanctions: guild.cross_server_sanctions_enabled,
        language: chosen(guild.language),
        discord_language: language::of_discord_server(guild_id).await,
        timezones: timezone::time_zone_choices(timezone)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        timezone: timezone.to_owned(),
    }))
}
