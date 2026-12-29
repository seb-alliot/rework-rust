//! What every public page of a server shares: anyone opens them, signed in or
//! not, so each says how often it may be read.
use runique::{
    axum::http::HeaderMap,
    prelude::{serde_json::json, *},
    translation::{current_lang, t},
    utils::aliases::ADb,
};

use super::features;
use base_discord_people::identities;
use base_web::{
    request::{VisitorIp, is_read_by_a_page},
    response::Failure,
};

const ICON_SIZE: u16 = 128;
/// The name of a server Discord doesn't tell.
pub const USUAL_SERVER_NAME: &str = "Kotbo Server";

/// The name and the icon of a server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServer {
    pub guild_name: String,
    pub guild_icon: Option<String>,
}

pub async fn shown_server(guild_id: &str) -> ShownServer {
    let (name, guild_icon) = identities::of_server(guild_id, ICON_SIZE)
        .await
        .unwrap_or_default();
    let guild_name = if name.is_empty() {
        USUAL_SERVER_NAME.to_string()
    } else {
        name
    };
    ShownServer {
        guild_name,
        guild_icon,
    }
}

/// Whether `module` runs on the server. A module turned off closes its page.
pub async fn runs(db: &ADb, guild_id: &str, module: &str) -> Result<bool, DbErr> {
    let known = features::of_server_named(db, guild_id).await?;
    Ok(known.is_some_and(|(.., running)| running.get(module) == Some(&true)))
}

/// The server the address names, read with `GuildInPath`.
pub fn known_id(guild_id: Option<String>) -> Result<String, Failure> {
    guild_id.ok_or_else(|| Failure::refused(StatusCode::BAD_REQUEST, &t("api.guild_id_invalid")))
}

/// Refuses the tools that copy what the pages show, not read by one of them.
pub fn admit_a_page(headers: &HeaderMap) -> Result<(), Failure> {
    if is_read_by_a_page(headers) {
        return Ok(());
    }
    let why = json!({ "error": "scraping_refused", "message": t("api.scraping_refused") });
    Err(Failure::Refused(StatusCode::FORBIDDEN, why))
}

/// Refuses, in the words of the text `why`, a visitor who reads more than `limit`
/// allows.
pub fn admit(limit: &RateLimiter, visitor: &VisitorIp, why: &str) -> Result<(), Failure> {
    if limit.is_allowed(&visitor.key()) {
        Ok(())
    } else {
        Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &t(why)))
    }
}

/// Where an answer that names people is kept for the visitor's language: someone
/// nobody knows is named in it. The bot's own `key` holds its French.
pub fn key_in_language(key: String) -> String {
    match current_lang().code() {
        "fr" => key,
        language => format!("{key}:{language}"),
    }
}
