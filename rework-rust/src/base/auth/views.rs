//! `/api/auth/*` and `/api/config`, as the bot answers them.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::translation::t;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    security::csrf::CsrfToken,
    sha2::Digest,
};

use super::{
    application::application_visited,
    cookies::{
        ATTRIBUTION_COOKIE, RETURN_COOKIE, STATE_COOKIE, VERIFIER_COOKIE, cookie_value,
        expired_oauth_cookies, expired_session_cookies, oauth_cookie, session_cookie,
    },
    session::{SessionError, close_session, open_session, session_of},
};
use base_bot::relay::forward_to_bot;
use base_discord::requests::oauth;
use base_security::crypto::random_text;
use base_settings::SETTINGS;
use base_web::{
    custom_domain,
    request::{is_from_dashboard, non_empty, valid_discord_id},
    response::{json_error, missing_settings_response, redirect_with_cookies, set_cookies},
};
use base_writing::format::iso_date;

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

/// `/api/auth/discord/login`
pub async fn login(Query(asked): Query<LoginQuery>) -> Response {
    send_to_discord(asked.return_to, "identify guilds")
}

/// `/api/auth/discord/widget-login`
pub async fn widget_login(Query(asked): Query<LoginQuery>) -> Response {
    send_to_discord(asked.return_to, "identify guilds openid sdk.social_layer")
}

/// Sends the member to Discord. The state and the verifier stay in cookies:
/// `callback` only accepts an answer to a question this browser asked.
fn send_to_discord(return_to: Option<String>, scope: &str) -> Response {
    let missing = SETTINGS.missing_for_login();
    if !missing.is_empty() {
        return missing_settings_response(&missing);
    }
    let Ok(application) = application_visited() else {
        return redirect_to_dashboard("/login?error=auth_failed", &[]);
    };
    let (Some(state), Some(verifier)) = (random_text::<24>(), random_text::<48>()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let Some(url) = oauth::authorize_url(&application, scope, &state, &challenge) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let return_to = safe_dashboard_path(return_to);
    redirect_with_cookies(
        &url,
        &[
            oauth_cookie(STATE_COOKIE, &state),
            oauth_cookie(VERIFIER_COOKIE, &verifier),
            oauth_cookie(RETURN_COOKIE, &return_to),
        ],
    )
}

/// `/api/auth/discord/callback`: where Discord sends the member back.
pub async fn callback(
    Extension(engine): Extension<AEngine>,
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
        return redirect_to_dashboard(&format!("/onboarding?guild_id={guild_id}"), &[]);
    }

    let headers = request.headers();
    let CallbackQuery { code, state, .. } = asked;
    let expected = cookie_value(headers, STATE_COOKIE);
    let verifier = cookie_value(headers, VERIFIER_COOKIE);
    let return_to = cookie_value(headers, RETURN_COOKIE).and_then(|path| {
        runique::urlencoding::decode(path)
            .ok()
            .map(|path| path.into_owned())
    });

    let (Some(code), Some(verifier), true) = (
        code,
        verifier,
        expected.is_some() && state.as_deref() == expected,
    ) else {
        return redirect_to_dashboard("/login?error=invalid_state", &expired_oauth_cookies());
    };
    match sign_in(&engine, &code, verifier).await {
        Ok(id) => {
            let mut cookies = expired_oauth_cookies();
            cookies.push(session_cookie(&id));
            let mut landing = safe_dashboard_path(return_to);
            // A server's own domain has that server's dashboard for home.
            if landing == "/"
                && let Some(domain) = custom_domain::visited()
            {
                landing = format!("/dashboard/{}", domain.guild_id);
            }
            redirect_to_dashboard(&landing, &cookies)
        }
        Err(error) => {
            tracing::error!(%error, "connexion Discord impossible");
            redirect_to_dashboard("/login?error=auth_failed", &expired_oauth_cookies())
        }
    }
}

async fn sign_in(engine: &AEngine, code: &str, verifier: &str) -> Result<String, SessionError> {
    let tokens = oauth::exchange(&application_visited()?, code, verifier).await?;
    let user = oauth::signed_in_user(&tokens.access_token).await?;
    open_session(engine, user, &tokens).await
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
    Extension(engine): Extension<AEngine>,
    Extension(csrf): Extension<CsrfToken>,
    headers: http::HeaderMap,
) -> Result<Response, SessionError> {
    let csrf = csrf.masked().ok().map(|token| token.0);
    let Some(session) = session_of(Some(&engine), &headers).await? else {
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

/// `POST /api/auth/logout`. The CSRF middleware lets a form through without its
/// token, for the form itself to check: the page's origin covers that case.
pub async fn logout(
    Extension(engine): Extension<AEngine>,
    headers: http::HeaderMap,
) -> Result<Response, SessionError> {
    if !is_from_dashboard(&headers) {
        return Ok(json_error(
            StatusCode::FORBIDDEN,
            &t("api.forbidden_origin"),
        ));
    }
    close_session(&engine, &headers).await?;
    let mut response = Json(serde_json::json!({ "success": true })).into_response();
    set_cookies(&mut response, &expired_session_cookies());
    Ok(response)
}

/// A path of the dashboard, `/` for anything that could leave it. A browser
/// reads `/\host` as `//host` and drops tabs and line breaks.
fn safe_dashboard_path(path: Option<String>) -> String {
    path.filter(|path| {
        path.starts_with('/')
            && !path.starts_with("//")
            && !path.contains('\\')
            && !path.contains(char::is_control)
    })
    .unwrap_or_else(|| "/".to_string())
}

fn redirect_to_dashboard(path: &str, cookies: &[String]) -> Response {
    redirect_with_cookies(
        &format!("{}{path}", custom_domain::dashboard_url()),
        cookies,
    )
}
