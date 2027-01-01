//! The dashboard's sessions. Runique opens and closes them; Redis keeps what
//! Discord gave of the member, under a key held by Runique's session, in the
//! format the bot reads. Any change here must be made in the bot's
//! `sessionStore.ts` too.
use redis::{AsyncCommands, ExistenceCheck, SetExpiry, SetOptions, aio::ConnectionManager};
use runique::{
    auth, axum::http::Extensions, prelude::*, tower_sessions::Session as BrowserSession,
};

use super::{
    account::account_of,
    application::application_visited,
    cipher::{Encrypted, decrypt, encrypt},
    session_error::SessionError,
};
use base_bot::visitor_session;
use base_discord::{
    DiscordError,
    requests::oauth::{self, Tokens},
};
use base_redis::connection;
use base_security::crypto::{random_text, sha256_hex};
use base_settings::DEFAULT_INSTANCE;

/// What Redis keeps outlasts Runique's session by an hour: a visit puts its end off
/// once that hour is used, instead of writing it again at each request.
const SPARE_MS: i64 = 60 * 60 * 1000;

/// A Discord token this close to its end is renewed.
const RENEWAL_MARGIN_MS: i64 = 60_000;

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
pub async fn session_of(request: &Extensions) -> Result<Option<Session>, SessionError> {
    let Some(id) = visitor_session::key_of_member(request).await? else {
        return Ok(None);
    };
    let engine = request.get::<AEngine>().ok_or(SessionError::NoRedis)?;
    let session = load_session(&mut session_store(engine)?, &id, lifetime(engine)).await?;
    if session.is_none()
        && let Some(browser) = request.get::<BrowserSession>()
    {
        // What Redis kept has ended: Runique's session ends with it.
        auth::logout(browser, None).await?;
    }
    Ok(session)
}

/// Signs `user` in on this browser.
pub async fn open_session(
    engine: &AEngine,
    browser: &BrowserSession,
    user: oauth::User,
    tokens: &Tokens,
) -> Result<(), SessionError> {
    let account = account_of(&engine.db, &user.id).await?;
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
        expires_at: now + lifetime(engine) + SPARE_MS,
    };
    // Someone signing in again leaves nothing behind in Redis. The new session also
    // gets another id: a request still under way can only close the former one.
    close_session(engine, browser).await?;
    let redis = &mut session_store(engine)?;
    save_session(redis, &id, &session, now, ExistenceCheck::NX).await?;
    auth::login(browser, &account, None, false).await?;
    visitor_session::keep_key(browser, &id).await?;
    Ok(())
}

/// Closes the session of this browser, if it has one, with what Redis keeps of it.
pub async fn close_session(engine: &AEngine, browser: &BrowserSession) -> Result<(), SessionError> {
    let id = visitor_session::key_in(browser).await?;
    // First, so that the browser is signed out even when Redis doesn't answer.
    auth::logout(browser, None).await?;
    if let Some(id) = id {
        delete_session(&mut session_store(engine)?, &id).await?;
    }
    Ok(())
}

fn session_store(engine: &AEngine) -> Result<ConnectionManager, SessionError> {
    connection::shared_redis(engine).ok_or(SessionError::NoRedis)
}

/// How long Runique's session lasts after the member's last visit, in milliseconds:
/// `with_session_duration` of `main.rs`.
fn lifetime(engine: &AEngine) -> i64 {
    let session = &engine.config.server.session;
    session.signed_in_duration.whole_seconds() * 1000
}

/// One renewal at a time: Discord ends a refresh token at its first use, and a
/// page sends many requests at once.
static RENEWING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

impl Session {
    /// Whether Runique's session, put off by this visit, would outlive it.
    fn ends_too_soon(&self, now: i64, lifetime: i64) -> bool {
        self.expires_at < now + lifetime
    }

    fn needs_renewal(&self, now: i64) -> bool {
        self.discord_refresh_token.is_some()
            && self.discord_token_expires_at <= now + RENEWAL_MARGIN_MS
    }
}

/// The session behind a key; `None` when it doesn't exist, has
/// expired or can't be read. Its Discord token is renewed when it is about to
/// expire, and its end put off as Runique's is. An error says nothing about the
/// session, which stays open.
async fn load_session(
    redis: &mut ConnectionManager,
    id: &str,
    lifetime: i64,
) -> Result<Option<Session>, SessionError> {
    let now = Utc::now().timestamp_millis();
    let session = stored_session(redis, id, now).await?;
    if !session
        .as_ref()
        .is_some_and(|session| session.needs_renewal(now) || session.ends_too_soon(now, lifetime))
    {
        return Ok(session);
    }
    let _turn = RENEWING.lock().await;
    // Another request may have renewed it while this one waited.
    let Some(mut session) = stored_session(redis, id, now).await? else {
        return Ok(None);
    };
    let is_put_off = session.ends_too_soon(now, lifetime);
    if is_put_off {
        session.expires_at = now + lifetime + SPARE_MS;
    }
    let Some(refresh_token) = session
        .discord_refresh_token
        .as_ref()
        .filter(|_| session.needs_renewal(now))
    else {
        if is_put_off {
            save_session(redis, id, &session, now, ExistenceCheck::XX).await?;
        }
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
    save_session(redis, id, &session, now, ExistenceCheck::XX).await?;
    Ok(Some(session))
}

/// What Redis holds for a key, if it is a session still open. One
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

/// `when`: `XX` for a session already kept, so that one closed meanwhile stays closed.
async fn save_session(
    redis: &mut ConnectionManager,
    id: &str,
    session: &Session,
    now: i64,
    when: ExistenceCheck,
) -> Result<(), SessionError> {
    let json = serde_json::to_string(session).map_err(|_| SessionError::Encryption)?;
    let seconds = ((session.expires_at - now + 999) / 1000).max(1);
    let seconds = u64::try_from(seconds).unwrap_or(1);
    let options = SetOptions::default()
        .conditional_set(when)
        .with_expiration(SetExpiry::EX(seconds));
    let _: Option<String> = redis.set_options(redis_key_of(id), json, options).await?;
    Ok(())
}

/// Redis never holds the key itself, only its hash.
fn redis_key_of(id: &str) -> String {
    format!("kotbo:dashboard-session:{}", sha256_hex(id))
}
