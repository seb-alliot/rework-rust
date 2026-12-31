//! The server a channel is in, as one piece of work needs it.
use runique::{prelude::*, translation::Lang};

use base_discord::{
    DiscordError,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member, Server},
};
use base_settings::SETTINGS;
use discord_shared::{
    language::{said_with, spoken},
    server::server_settings,
};
use guild_temp_voice::{
    generators::{self, Generator},
    settings::ServerSettings,
};

use crate::channel::held::held;

pub struct Around {
    pub engine: AEngine,
    pub guild_id: String,
    pub bot_id: String,
    pub lang: Lang,
    pub settings: ServerSettings,
    pub generators: Vec<Generator>,
    /// Both were there when this was made.
    server: Arc<Option<Server>>,
    bot: Arc<Option<Member>>,
}

impl Around {
    /// `None` for a server without settings, or that the bot is no longer in.
    pub async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Self>, DiscordError> {
        let Some(settings) = ServerSettings::read(engine, guild_id).await else {
            return Ok(None);
        };
        let bot_id = server::bot_id().await?;
        let (server, bot) =
            tokio::try_join!(server::server(guild_id), server::member(guild_id, &bot_id))?;
        let (Some(described), Some(_)) = (&*server, &*bot) else {
            return Ok(None);
        };
        let lang = language_of(engine, described).await;
        Ok(Some(Self {
            engine: engine.clone(),
            guild_id: guild_id.to_string(),
            bot_id,
            lang,
            generators: generators::of_server(&settings, guild_id),
            settings,
            server,
            bot,
        }))
    }

    pub fn db(&self) -> &ADb {
        &self.engine.db
    }

    pub fn server(&self) -> &Server {
        let server = (*self.server).as_ref();
        server.expect("it is only made of a server that was read")
    }

    /// Said under a private message.
    pub fn sent_from(&self) -> String {
        let server = self.server().name.as_str();
        said_with(self.lang, "y3_patch_sent_from", &[("server", server)])
    }

    pub fn bot(&self) -> &Member {
        let bot = (*self.bot).as_ref();
        bot.expect("it is only made where the bot was found")
    }

    /// The roles of the staff that can be given an entrance: `@everyone` isn't one.
    pub fn staff_role_ids(&self) -> Vec<&str> {
        let mut roles: Vec<&str> = Vec::new();
        for id in self.settings.staff_role_ids() {
            if id != self.guild_id && !roles.contains(&id) {
                roles.push(id);
            }
        }
        roles
    }

    /// The category of a temporary channel. One that was made a moment ago may not be
    /// listed yet: it is then in that of the generator that opened it.
    pub fn category_of(&self, channel_id: &str, generator_id: Option<&str>) -> Option<&str> {
        if let Some(channel) = self.server().channel(channel_id) {
            return channel.parent_id();
        }
        let mut generators = self.generators.iter();
        let opened_by = generators.find(|one| Some(one.channel_id.as_str()) == generator_id);
        opened_by.and_then(|generator| generator.category_id.as_deref())
    }

    pub fn is_admin(&self, member: &Member) -> bool {
        held(self.server(), member, &[]) & ADMINISTRATOR != 0
    }

    /// Whether the owner of a channel may do nothing against them.
    pub fn is_protected(&self, member: &Member) -> bool {
        SETTINGS.discord_owner_id.as_deref() == Some(member.id()) || self.is_staff(member)
    }

    /// Whether they may act on the channels of others, up to what the server lets the staff
    /// do.
    pub fn is_staff(&self, member: &Member) -> bool {
        self.is_admin(member)
            || self
                .settings
                .staff_role_ids()
                .any(|id| member.has_role(id) || id == self.guild_id)
    }
}

pub async fn language_of(engine: &AEngine, server: &Server) -> Lang {
    let settings = server_settings::ServerSettings::read(engine, server.id()).await;
    let settings = settings.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id = server.id(), "langue du serveur illisible");
        None
    });
    let chosen = settings.and_then(|settings| settings.language);
    spoken(chosen.as_deref(), server.preferred_locale.as_deref())
}

/// The current time in milliseconds, as the channels are remembered.
pub fn now_in_ms() -> i64 {
    Utc::now().timestamp_millis()
}
