//! The dashboard's sessions, in the format the TypeScript bot writes them in
//! Redis: signed in on one server, a member is signed in on the other. Any
//! change here must be made in the bot's `sessionStore.ts` too.
use runique::translation::t;
use std::fmt;

use redis::{AsyncCommands, RedisError, aio::ConnectionManager};
use runique::{axum::http, prelude::*};

use super::{
    application::application_visited,
    cipher::{Encrypted, decrypt, encrypt},
    cookies::session_id_of,
};
use base_database::redis_db;
use base_discord::{
    DiscordError,
    requests::oauth::{self, Tokens},
};
use base_security::crypto::{random_text, sha256_hex};
use base_settings::DEFAULT_INSTANCE;
use base_web::response::json_error;

/// Seven days.
pub const TTL_SECONDS: i64 = 7 * 24 * 60 * 60;

/// A Discord token this close to its end is renewed.
const RENEWAL_MARGIN_MS: i64 = 60_000;

#[derive(Debug)]
pub enum SessionError {
    /// Neither `REDIS_URL` nor `REDIS_HOST` is set.
    NoRedis,
    Redis(RedisError),
    Discord(DiscordError),
    /// The system gave no random bytes, or the encryption failed.
    Encryption,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRedis => f.write_str("REDIS_URL et REDIS_HOST sont absents"),
            Self::Redis(error) => write!(f, "Redis : {error}"),
            Self::Discord(error) => write!(f, "Discord : {error}"),
            Self::Encryption => f.write_str("chiffrement de la session impossible"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<RedisError> for SessionError {
    fn from(error: RedisError) -> Self {
        Self::Redis(error)
    }
}

impl From<DiscordError> for SessionError {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

/// The session couldn't be read, which doesn't mean there is none.
impl IntoResponse for SessionError {
    fn into_response(self) -> Response {
        tracing::error!(error = %self, "sessions du dashboard indisponibles");
        json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            &t("api.sessions_unavailable"),
        )
    }
}

/// What Redis holds, as JSON. Dates are in milliseconds.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    version: u8,
    instance_id: String,
    pub user_id: String,
    pub username: String,
    pub avatar: Option<String>,
    discord_access_token: Encrypted,
    discord_refresh_token: Option<Encrypted>,
    discord_token_expires_at: i64,
    created_at: i64,
    pub expires_at: i64,
}

impl Session {
    /// Whether the member signed in `hours` ago or more.
    pub fn is_older_than(&self, hours: i64) -> bool {
        Utc::now().timestamp_millis() - self.created_at >= hours * 60 * 60 * 1000
    }

    /// The member's Discord token; `None` when it can't be decrypted.
    pub fn access_token(&self) -> Option<String> {
        decrypt(&self.discord_access_token)
    }
}

/// The session of whoever sent the request; `None` when they aren't signed in.
pub async fn session_of(
    engine: Option<&AEngine>,
    headers: &http::HeaderMap,
) -> Result<Option<Session>, SessionError> {
    let Some(id) = session_id_of(headers) else {
        return Ok(None);
    };
    load_session(&mut session_store(engine)?, id).await
}

/// Opens a session for `user` and returns its id, the cookie's value.
pub async fn open_session(
    engine: &AEngine,
    user: oauth::User,
    tokens: &Tokens,
) -> Result<String, SessionError> {
    let id = random_text::<32>().ok_or(SessionError::Encryption)?;
    let now = Utc::now().timestamp_millis();
    let session = Session {
        version: 1,
        instance_id: DEFAULT_INSTANCE.to_string(),
        user_id: user.id,
        username: user.username,
        avatar: user.avatar,
        discord_access_token: encrypt(&tokens.access_token)?,
        discord_refresh_token: tokens.refresh_token.as_deref().map(encrypt).transpose()?,
        discord_token_expires_at: tokens.expires_at(now),
        created_at: now,
        expires_at: now + TTL_SECONDS * 1000,
    };
    save_session(&mut session_store(Some(engine))?, &id, &session, now).await?;
    Ok(id)
}

/// Closes the session of whoever sent the request, if they have one.
pub async fn close_session(
    engine: &AEngine,
    headers: &http::HeaderMap,
) -> Result<(), SessionError> {
    match session_id_of(headers) {
        Some(id) => delete_session(&mut session_store(Some(engine))?, id).await,
        None => Ok(()),
    }
}

fn session_store(engine: Option<&AEngine>) -> Result<ConnectionManager, SessionError> {
    engine
        .and_then(redis_db::shared_redis)
        .ok_or(SessionError::NoRedis)
}

/// One renewal at a time: Discord ends a refresh token at its first use, and a
/// page sends many requests at once.
static RENEWING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Session {
    fn needs_renewal(&self, now: i64) -> bool {
        self.discord_refresh_token.is_some()
            && self.discord_token_expires_at <= now + RENEWAL_MARGIN_MS
    }
}

/// The session behind a cookie's value; `None` when it doesn't exist, has
/// expired or can't be read. Its Discord token is renewed when it is about to
/// expire. An error says nothing about the session, which stays open.
async fn load_session(
    redis: &mut ConnectionManager,
    id: &str,
) -> Result<Option<Session>, SessionError> {
    let now = Utc::now().timestamp_millis();
    let session = stored_session(redis, id, now).await?;
    if !session
        .as_ref()
        .is_some_and(|session| session.needs_renewal(now))
    {
        return Ok(session);
    }
    let _turn = RENEWING.lock().await;
    // Another request may have renewed it while this one waited.
    let Some(mut session) = stored_session(redis, id, now).await? else {
        return Ok(None);
    };
    let Some(refresh_token) = session
        .discord_refresh_token
        .as_ref()
        .filter(|_| session.needs_renewal(now))
    else {
        return Ok(Some(session));
    };
    let Some(refresh_token) = decrypt(refresh_token) else {
        delete_session(redis, id).await?;
        return Ok(None);
    };
    let tokens = match oauth::renew(&application_visited()?, &refresh_token).await {
        Ok(tokens) => tokens,
        Err(DiscordError::Refused(_)) => {
            // The bot shares the sessions: it may have renewed this one first.
            let renewed = stored_session(redis, id, now)
                .await?
                .filter(|session| !session.needs_renewal(now));
            if renewed.is_none() {
                delete_session(redis, id).await?;
            }
            return Ok(renewed);
        }
        Err(error) => return Err(SessionError::Discord(error)),
    };
    session.discord_access_token = encrypt(&tokens.access_token)?;
    session.discord_refresh_token = Some(encrypt(
        tokens.refresh_token.as_deref().unwrap_or(&refresh_token),
    )?);
    session.discord_token_expires_at = tokens.expires_at(now);
    save_session(redis, id, &session, now).await?;
    Ok(Some(session))
}

/// What Redis holds for the cookie's value, if it is a session still open. One
/// that can't be read is deleted.
async fn stored_session(
    redis: &mut ConnectionManager,
    id: &str,
    now: i64,
) -> Result<Option<Session>, SessionError> {
    let stored: Option<String> = redis.get(redis_key_of(id)).await?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    let session = serde_json::from_str::<Session>(&stored)
        .ok()
        .filter(|session| {
            session.version == 1
                && session.instance_id == DEFAULT_INSTANCE
                && session.expires_at > now
        });
    if session.is_none() {
        delete_session(redis, id).await?;
    }
    Ok(session)
}

async fn delete_session(redis: &mut ConnectionManager, id: &str) -> Result<(), SessionError> {
    let _: usize = redis.del(redis_key_of(id)).await?;
    Ok(())
}

async fn save_session(
    redis: &mut ConnectionManager,
    id: &str,
    session: &Session,
    now: i64,
) -> Result<(), SessionError> {
    let json = serde_json::to_string(session).map_err(|_| SessionError::Encryption)?;
    let seconds = ((session.expires_at - now + 999) / 1000).max(1);
    let seconds = u64::try_from(seconds).unwrap_or(1);
    let _: () = redis.set_ex(redis_key_of(id), json, seconds).await?;
    Ok(())
}

/// Redis never holds the cookie's value, only its hash.
fn redis_key_of(id: &str) -> String {
    format!("kotbo:dashboard-session:{}", sha256_hex(id))
}
