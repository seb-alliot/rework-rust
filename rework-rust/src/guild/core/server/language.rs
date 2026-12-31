//! The language the bot answers in. Without a choice, it follows the one the server
//! declares on Discord. `guild_bot_language` changes it.
use runique::{prelude::*, translation::Lang};

use base_database::db::read_column;
use base_discord::server_content::server::{self, Server};
pub use base_writing::languages::AVAILABLE;
use entities_servers::guild;

const FALLBACK: &str = "en";

/// Where the language of a server comes from.
#[derive(Clone, Copy)]
pub struct Spoken {
    /// By its administrators.
    pub chosen: Option<&'static str>,
    /// Declared on Discord; out of reach, it only costs this.
    pub detected: Option<&'static str>,
}

impl Spoken {
    /// A server the database doesn't know yet has chosen nothing.
    pub async fn on(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let chosen = read_column::<guild::Entity, Option<String>>(
            db,
            guild::Column::Language,
            (guild::Column::Id, guild_id),
        )
        .await?;
        Ok(Self {
            chosen: chosen.flatten().as_deref().and_then(known),
            detected: of_discord_server(guild_id).await,
        })
    }

    pub fn locale(&self) -> &'static str {
        self.chosen.or(self.detected).unwrap_or(FALLBACK)
    }

    pub fn mode(&self) -> &'static str {
        if self.chosen.is_some() {
            "manual"
        } else {
            "auto"
        }
    }
}

/// The language the bot speaks on the server: `chosen` (the server's own
/// setting), else the one it declares on Discord. Discord out of reach only
/// costs that last one.
pub async fn spoken(guild_id: &str, chosen: Option<&str>) -> Lang {
    let language = match chosen.and_then(known) {
        Some(chosen) => chosen,
        None => of_discord_server(guild_id).await.unwrap_or(FALLBACK),
    };
    Lang::from(language)
}

/// [`spoken`], for who hasn't read the setting of the server.
pub async fn spoken_on(db: &ADb, guild_id: &str) -> Lang {
    spoken(guild_id, setting(db, guild_id).await.as_deref()).await
}

/// The language the server chose for the bot, the usual one without a choice:
/// what the bot writes in when it doesn't ask Discord.
pub async fn chosen(db: &ADb, guild_id: &str) -> Lang {
    let chosen = setting(db, guild_id).await;
    Lang::from(chosen.as_deref().and_then(known).unwrap_or(FALLBACK))
}

/// What the server chose; a failed read counts as no choice.
async fn setting(db: &ADb, guild_id: &str) -> Option<String> {
    let chosen: Result<Option<Option<String>>, DbErr> =
        read_column::<guild::Entity, _>(db, guild::Column::Language, (guild::Column::Id, guild_id))
            .await;
    chosen.ok().flatten().flatten()
}

/// The language to speak for the one the server declares; `None` when Discord
/// doesn't say.
pub async fn of_discord_server(guild_id: &str) -> Option<&'static str> {
    declared_by(&*server::server(guild_id).await.ok()?)
}

fn declared_by(server: &Option<Server>) -> Option<&'static str> {
    server.as_ref()?.preferred_locale.as_deref().map(closest)
}

pub fn known(language: &str) -> Option<&'static str> {
    AVAILABLE.into_iter().find(|known| *known == language)
}

/// The language to speak where Discord's `locale` is in use.
pub fn closest(locale: &str) -> &'static str {
    let language = locale.get(..2);
    if language.is_some_and(|language| language.eq_ignore_ascii_case("fr")) {
        "fr"
    } else {
        "en"
    }
}
