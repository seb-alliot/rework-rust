//! `GET /api/verify/{guild_id}/{token}/oauth`: sends a member asked to prove
//! who they are to Discord, which sends them back to `discord_answer` with what the
//! server's level of verification asks for.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::{
    axum::http::{HeaderValue, header},
    prelude::*,
    translation::t,
};

use super::pending;
use base_settings::SETTINGS;
use base_web::{public_address::api_url, response::Failure};
use base_writing::sent_values::Filled;
use entities_protection::security_verification::VerificationLevel;

const DISCORD_AUTHORIZE: &str = "https://discord.com/api/oauth2/authorize";

#[derive(Deserialize)]
pub struct AskedInPath {
    guild_id: String,
    token: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, rename = "clientInfo")]
    client_info: Option<String>,
}

/// What Discord gives back with the member, in the order the bot wrote it.
#[derive(Serialize)]
struct State<'a> {
    #[serde(rename = "guildId")]
    guild_id: &'a str,
    token: &'a str,
    #[serde(rename = "clientInfo")]
    client_info: Option<&'a str>,
}

/// A 302, as the bot answers: Runique's own redirection is a 303.
pub(super) fn sent_to(link: &str) -> Result<Response, Failure> {
    let Ok(link) = HeaderValue::from_str(link) else {
        let why = t("api.route_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok((StatusCode::FOUND, [(header::LOCATION, link)]).into_response())
}

/// The page of the verification, with what became of it.
pub(super) fn page_of(guild_id: &str, token: &str, said: &str) -> String {
    let (guild_id, token) = (
        runique::urlencoding::encode(guild_id),
        runique::urlencoding::encode(token),
    );
    format!(
        "{}/verify/{guild_id}/{token}?{said}",
        SETTINGS.dashboard_url
    )
}

/// Where Discord sends the member back: the same address both times it is asked.
pub(super) fn return_address() -> String {
    format!("{}/api/verify/callback", api_url())
}

/// What Discord is asked about the member, by level.
fn scope(level: &VerificationLevel) -> &'static str {
    match level {
        VerificationLevel::Medium => "identify email",
        VerificationLevel::High => "identify email connections guilds guilds.members.read",
        VerificationLevel::Link | VerificationLevel::Low => "identify",
    }
}

pub async fn start(
    Extension(engine): Extension<AEngine>,
    Path(AskedInPath { guild_id, token }): Path<AskedInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    if !SETTINGS.missing_for_config().is_empty() {
        let why = t("api.oauth_settings_invalid");
        return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
    }
    let pending = pending::of_token(&engine.db, &token).await?;
    let Some(pending) = pending.filter(|pending| pending.guild_id == guild_id) else {
        return sent_to(&page_of(&guild_id, &token, "error=expired"));
    };

    let state = State {
        guild_id: &guild_id,
        token: &token,
        client_info: asked.client_info.filled(),
    };
    let state = URL_SAFE_NO_PAD.encode(serde_json::to_string(&state).unwrap_or_default());
    let link = format!(
        "{DISCORD_AUTHORIZE}?client_id={}&redirect_uri={}&response_type=code&scope={}&state={state}",
        SETTINGS.discord_client_id,
        runique::urlencoding::encode(&return_address()),
        runique::urlencoding::encode(scope(&pending.level)),
    );
    sent_to(&link)
}
