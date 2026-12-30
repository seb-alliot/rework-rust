//! Why a session couldn't be opened, read or closed.
use std::fmt;

use redis::RedisError;
use runique::{auth::LoginError, prelude::*, sea_orm::DbErr, tower_sessions, translation::t};

use base_discord::DiscordError;
use base_web::response::json_error;

#[derive(Debug)]
pub enum SessionError {
    /// Neither `REDIS_URL` nor `REDIS_HOST` is set.
    NoRedis,
    Redis(RedisError),
    Discord(DiscordError),
    /// The member's account couldn't be read or made.
    Account(DbErr),
    /// Runique's session couldn't be read or written.
    Browser(tower_sessions::session::Error),
    /// Runique refused to sign the account in.
    Refused(LoginError),
    /// The system gave no random bytes, or the encryption failed.
    Encryption,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRedis => f.write_str("REDIS_URL et REDIS_HOST sont absents"),
            Self::Redis(error) => write!(f, "Redis : {error}"),
            Self::Discord(error) => write!(f, "Discord : {error}"),
            Self::Account(error) => write!(f, "compte : {error}"),
            Self::Browser(error) => write!(f, "session : {error}"),
            Self::Refused(error) => write!(f, "connexion refusée : {error}"),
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

impl From<DbErr> for SessionError {
    fn from(error: DbErr) -> Self {
        Self::Account(error)
    }
}

impl From<tower_sessions::session::Error> for SessionError {
    fn from(error: tower_sessions::session::Error) -> Self {
        Self::Browser(error)
    }
}

impl From<LoginError> for SessionError {
    fn from(error: LoginError) -> Self {
        Self::Refused(error)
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
