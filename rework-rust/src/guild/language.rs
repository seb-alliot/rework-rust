//! `/api/dashboard/guilds/{guild_id}/language`: the language the bot answers in.
//! Without a choice, it follows the one the server declares on Discord.
use runique::translation::{Lang, t};
use runique::{prelude::*, utils::aliases::ADb};
use serde_json::{Value, json};

use super::{access::InGuild, not_found, save};
use crate::{
    common::{
        bot_cache::forget_server,
        db::read_column,
        request::JsonBody,
        response::{Failure, json_error},
    },
    discord::server::{self, Server},
    entities::guild,
};

/// The languages the bot speaks.
pub const AVAILABLE: [&str; 2] = ["fr", "en"];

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
    let Some(chosen) = chosen else {
        return Ok(not_found());
    };
    shown(&member.guild_id, chosen.as_deref().and_then(known)).await
}

pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let asked = body.get("language");
    let automatic = body.get("mode").and_then(Value::as_str) == Some("auto")
        || asked.is_some_and(Value::is_null);
    let chosen = if automatic {
        None
    } else {
        let Some(language) = asked.and_then(Value::as_str).and_then(known) else {
            return Ok(json_error(
                StatusCode::BAD_REQUEST,
                &t("api.language_invalid"),
            ));
        };
        Some(language)
    };
    let changes = guild::ActiveModel {
        language: Set(chosen.map(str::to_string)),
        ..Default::default()
    };
    if !save(&engine.db, &member.guild_id, changes).await? {
        return Ok(not_found());
    }
    forget_server(&engine, &member.guild_id).await;
    shown(&member.guild_id, chosen).await
}

async fn shown(guild_id: &str, chosen: Option<&str>) -> Result<Response, Failure> {
    // Discord out of reach only costs what it declares: the choice is saved.
    let detected = of_discord_server(guild_id).await;
    Ok(Json(json!({
        "mode": if chosen.is_some() { "manual" } else { "auto" },
        "locale": chosen.or(detected).unwrap_or(FALLBACK),
        "detected": detected,
        "available": AVAILABLE,
        // The messages the bot left on the server, to write again in the new
        // language: none is published from here yet.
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
