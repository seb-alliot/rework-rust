//! `GET /api/verify/{guild_id}/{token}/oauth`: sends a member asked to prove
//! who they are to Discord, which sends them back to the bot with what the
//! server's level of verification asks for.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use runique::{
    axum::http::{HeaderValue, header},
    prelude::*,
    translation::t,
};

use crate::{
    common::{db::now, response::Failure},
    entities::security_verification::{
        ActiveModel, Column, Entity, VerificationLevel, VerificationStatus,
    },
    settings::{SETTINGS, text},
};

const DISCORD_AUTHORIZE: &str = "https://discord.com/api/oauth2/authorize";
/// Where the bot listens when nothing says where it is reached.
const LOCAL_API: &str = "http://localhost:8787";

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

/// What Discord gives back to the bot, in the order the bot writes it.
#[derive(Serialize)]
struct State<'a> {
    #[serde(rename = "guildId")]
    guild_id: &'a str,
    token: &'a str,
    #[serde(rename = "clientInfo")]
    client_info: Option<&'a str>,
}

/// A 302, as the bot answers: Runique's own redirection is a 303.
fn sent_to(link: &str) -> Result<Response, Failure> {
    let Ok(link) = HeaderValue::from_str(link) else {
        let why = t("api.route_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok((StatusCode::FOUND, [(header::LOCATION, link)]).into_response())
}

/// Where Discord is reached from outside: the sign-in's own address tells it.
fn api_url() -> String {
    Url::parse(&SETTINGS.discord_redirect_uri).map_or_else(
        |_| {
            let set = text("VITE_API_URL").unwrap_or_else(|| LOCAL_API.to_string());
            set.strip_suffix('/').unwrap_or(&set).to_string()
        },
        |url| url.origin().ascii_serialization(),
    )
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
    let db = &engine.db;
    let pending = Entity::find()
        .filter(Column::Token.eq(token.as_str()))
        .one(db)
        .await?;
    // A request past its end is marked so, whatever became of it.
    let mut still_pending = None;
    if let Some(found) = pending {
        if found.expires_at < now() {
            let ended = ActiveModel {
                id: Set(found.id),
                status: Set(VerificationStatus::Expired),
                ..Default::default()
            };
            ended.update(db).await?;
        } else if found.status == VerificationStatus::Pending {
            still_pending = Some(found);
        }
    }
    let Some(pending) = still_pending.filter(|pending| pending.guild_id == guild_id) else {
        let page = format!(
            "{}/verify/{guild_id}/{token}?error=expired",
            SETTINGS.dashboard_url
        );
        return sent_to(&page);
    };

    let state = State {
        guild_id: &guild_id,
        token: &token,
        client_info: asked.client_info.as_deref().filter(|info| !info.is_empty()),
    };
    let state = URL_SAFE_NO_PAD.encode(serde_json::to_string(&state).unwrap_or_default());
    let back_to = format!("{}/api/verify/callback", api_url());
    let link = format!(
        "{DISCORD_AUTHORIZE}?client_id={}&redirect_uri={}&response_type=code&scope={}&state={state}",
        SETTINGS.discord_client_id,
        urlencoding::encode(&back_to),
        urlencoding::encode(scope(&pending.level)),
    );
    sent_to(&link)
}
