//! `/api/dashboard/guilds/{guild_id}/language`: the language the bot answers in.
//! Without a choice, it follows the one the server declares on Discord.
use runique::prelude::*;
use serde_json::{Value, json};

use super::{access::InGuild, not_found, save};
use crate::{
    common::{
        db::read_column,
        request::JsonBody,
        response::{Failure, json_error},
    },
    discord::server,
    entities::guild,
};

const AVAILABLE: [&str; 2] = ["fr", "en"];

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
                "Langue invalide : utilisez 'fr', 'en', ou mode 'auto'",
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
    shown(&member.guild_id, chosen).await
}

async fn shown(guild_id: &str, chosen: Option<&str>) -> Result<Response, Failure> {
    let server = server::server(guild_id).await?;
    let detected = (*server)
        .as_ref()
        .and_then(|server| server.preferred_locale.as_deref())
        .map(closest);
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
