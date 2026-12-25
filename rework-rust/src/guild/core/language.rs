//! `/api/dashboard/guilds/{guild_id}/language`: the language the bot answers in.
//! Without a choice, it follows the one the server declares on Discord. The bot
//! changes it: it writes its published panels again in the new language.
use runique::prelude::serde_json::json;
use runique::translation::Lang;
use runique::{prelude::*, utils::aliases::ADb};

use super::access::InGuild;
pub use base::common::writing::languages::AVAILABLE;
use base::{
    common::{database::db::read_column, web::response::Failure},
    discord::server_content::server::{self, Server},
};
use entities_servers::guild;

const FALLBACK: &str = "en";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let chosen = read_column::<guild::Entity, Option<String>>(
        &engine.db,
        guild::Column::Language,
        (guild::Column::Id, &member.guild_id),
    )
    .await?;
    // A server the database doesn't know yet has chosen nothing.
    let chosen = chosen.flatten();
    let chosen = chosen.as_deref().and_then(known);
    // Discord out of reach only costs what it declares.
    let detected = of_discord_server(&member.guild_id).await;
    Ok(Json(json!({
        "mode": if chosen.is_some() { "manual" } else { "auto" },
        "locale": chosen.or(detected).unwrap_or(FALLBACK),
        "detected": detected,
        "available": AVAILABLE,
        // Only a change writes the bot's panels again.
        "rerender": null,
    }))
    .into_response())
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

/// The language the server chose for the bot, the usual one without a choice:
/// what the bot writes in when it doesn't ask Discord.
pub async fn chosen(db: &ADb, guild_id: &str) -> Lang {
    let chosen: Result<Option<Option<String>>, DbErr> =
        read_column::<guild::Entity, _>(db, guild::Column::Language, (guild::Column::Id, guild_id))
            .await;
    let chosen = chosen.ok().flatten().flatten();
    Lang::from(chosen.as_deref().and_then(known).unwrap_or(FALLBACK))
}

/// The language to speak for the one the server declares; `None` when Discord
/// doesn't say.
pub async fn of_discord_server(guild_id: &str) -> Option<&'static str> {
    declared_by(&*server::server(guild_id).await.ok()?)
}

fn declared_by(server: &Option<Server>) -> Option<&'static str> {
    server.as_ref()?.preferred_locale.as_deref().map(closest)
}

fn known(language: &str) -> Option<&'static str> {
    AVAILABLE.into_iter().find(|known| *known == language)
}

/// The language to speak where Discord's `locale` is in use.
fn closest(locale: &str) -> &'static str {
    if locale.to_lowercase().starts_with("fr") {
        "fr"
    } else {
        "en"
    }
}
