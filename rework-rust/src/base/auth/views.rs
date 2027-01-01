//! `/api/auth/*` and `/api/config`, as the bot answers them.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    security::csrf::CsrfToken,
    sha2::Digest,
    tower_sessions::Session as BrowserSession,
};

use super::{
    application::application_visited,
    cookies::{ATTRIBUTION_COOKIE, cookie_value},
    session::{open_session, session_of},
    session_error::SessionError,
};
use base_bot::relay::forward_to_bot;
use base_discord::requests::oauth;
use base_security::crypto::random_text;
use base_settings::SETTINGS;
use base_web::{
    custom_domain,
    request::{is_own_path, non_empty, valid_discord_id},
    response::missing_settings_response,
};
use base_writing::format::iso_date;

/// Where a member lands who asked for no page.
const HOME: &str = "/";

#[derive(Deserialize)]
pub struct LoginQuery {
    /// The dashboard's page to come back to.
    #[serde(rename = "returnTo", default, deserialize_with = "non_empty")]
    return_to: Option<String>,
}

/// What Discord sends back: from signing in, `code` and `state`; from adding
/// the bot, `guild_id`.
#[derive(Deserialize)]
pub struct CallbackQuery {
    #[serde(default, deserialize_with = "non_empty")]
    code: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    state: Option<String>,
    #[serde(default, deserialize_with = "valid_discord_id")]
    guild_id: Option<String>,
}

/// `/api/config`
pub async fn public_config() -> Response {
    let missing = SETTINGS.missing_for_config();
    if !missing.is_empty() {
        return missing_settings_response(&missing);
    }
    Json(serde_json::json!({ "discordClientId": SETTINGS.discord_client_id })).into_response()
}

/// What Discord's answer is checked against, kept in Runique's session while the
/// member signs in there: `callback` only accepts an answer to a question this
/// browser asked.
#[derive(Serialize, Deserialize)]
struct Departure {
    state: String,
    verifier: String,
    return_to: String,
}

/// Where the session holds the `Departure`.
const DEPARTURE: &str = "discord_sign_in";

/// `/api/auth/discord/login`
pub async fn login(browser: BrowserSession, Query(asked): Query<LoginQuery>) -> Response {
    send_to_discord(&browser, asked.return_to, "identify guilds").await
}

/// `/api/auth/discord/widget-login`
pub async fn widget_login(browser: BrowserSession, Query(asked): Query<LoginQuery>) -> Response {
    let scope = "identify guilds openid sdk.social_layer";
    send_to_discord(&browser, asked.return_to, scope).await
}

async fn send_to_discord(
    browser: &BrowserSession,
    return_to: Option<String>,
    scope: &str,
) -> Response {
    let missing = SETTINGS.missing_for_login();
    if !missing.is_empty() {
        return missing_settings_response(&missing);
    }
    let Ok(application) = application_visited() else {
        return redirect_to_dashboard("/login?error=auth_failed");
    };
    let (Some(state), Some(verifier)) = (random_text::<24>(), random_text::<48>()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let Some(url) = oauth::authorize_url(&application, scope, &state, &challenge) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let departure = Departure {
        state,
        verifier,
        return_to: return_to
            .filter(|path| is_own_path(path))
            .unwrap_or_else(|| HOME.to_string()),
    };
    if let Err(error) = browser.insert(DEPARTURE, departure).await {
        tracing::error!(%error, "départ vers Discord non gardé");
        return redirect_to_dashboard("/login?error=auth_failed");
    }
    Redirect::to(&url).into_response()
}

/// `/api/auth/discord/callback`: where Discord sends the member back.
pub async fn callback(
    Extension(engine): Extension<AEngine>,
    browser: BrowserSession,
    Query(asked): Query<CallbackQuery>,
    request: http::Request<Body>,
) -> Response {
    // Back from adding the bot to a server, not from signing in. From the
    // website, the bot records where that server comes from in its own
    // database; from the dashboard, there is nothing to record.
    if let Some(guild_id) = &asked.guild_id {
        let from_website =
            asked.state.is_some() || cookie_value(request.headers(), ATTRIBUTION_COOKIE).is_some();
        if from_website {
            return forward_to_bot(request).await;
        }
        return redirect_to_dashboard(&format!("/onboarding?guild_id={guild_id}"));
    }

    // Taken out of the session: an answer is accepted once.
    let departure = browser
        .remove::<Departure>(DEPARTURE)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "départ vers Discord illisible");
            None
        });
    let (Some(code), Some(departure)) = (
        asked.code,
        departure.filter(|departure| asked.state.as_ref() == Some(&departure.state)),
    ) else {
        return redirect_to_dashboard("/login?error=invalid_state");
    };
    if let Err(error) = sign_in(&engine, &browser, &code, &departure.verifier).await {
        tracing::error!(%error, "connexion Discord impossible");
        return redirect_to_dashboard("/login?error=auth_failed");
    }
    match custom_domain::visited() {
        // A server's own domain has that server's dashboard for home.
        Some(domain) if departure.return_to == HOME => {
            redirect_to_dashboard(&format!("/dashboard/{}", domain.guild_id))
        }
        _ => redirect_to_dashboard(&departure.return_to),
    }
}

async fn sign_in(
    engine: &AEngine,
    browser: &BrowserSession,
    code: &str,
    verifier: &str,
) -> Result<(), SessionError> {
    let tokens = oauth::exchange(&application_visited()?, code, verifier).await?;
    let user = oauth::signed_in_user(&tokens.access_token).await?;
    open_session(engine, browser, user, &tokens).await
}

#[derive(Serialize)]
struct Account<'a> {
    id: &'a str,
    username: &'a str,
    avatar: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurrentSession<'a> {
    authenticated: bool,
    csrf_token: Option<String>,
    user: Account<'a>,
    expires_at: Option<String>,
}

/// `/api/auth/session`: who is signed in, with the CSRF token the dashboard's
/// writes must carry. Only the origins CORS allows can read it.
pub async fn current_session(
    Extension(csrf): Extension<CsrfToken>,
    request: http::Extensions,
) -> Result<Response, SessionError> {
    let csrf = csrf.masked().ok().map(|token| token.0);
    let Some(session) = session_of(&request).await? else {
        let visitor = serde_json::json!({ "authenticated": false, "csrfToken": csrf });
        return Ok((StatusCode::UNAUTHORIZED, Json(visitor)).into_response());
    };
    let expires_at = DateTime::from_timestamp_millis(session.expires_at);
    Ok(Json(CurrentSession {
        authenticated: true,
        csrf_token: csrf,
        user: Account {
            id: &session.user_id,
            username: &session.username,
            avatar: session.avatar.as_deref(),
        },
        expires_at: expires_at.map(|date| iso_date(&date.naive_utc())),
    })
    .into_response())
}

fn redirect_to_dashboard(path: &str) -> Response {
    // `Url` encodes what a header can't hold, an accent in a path for one.
    match Url::parse(&format!("{}{path}", custom_domain::dashboard_url())) {
        Ok(address) => Redirect::to(address.as_str()).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
