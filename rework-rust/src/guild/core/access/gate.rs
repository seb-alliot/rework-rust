//! The gate of `/api/dashboard/guilds/{guild_id}/*`.
use std::sync::Arc;

use runique::translation::t;
use runique::{axum::http, prelude::*, utils::aliases::ADb};

use super::{Access, activity, resolve};
use base::{
    auth::{session::Session, signed_in::SignedIn},
    common::{
        web::{
            limits::rate_limiter,
            request::{GuildInPath, is_from_dashboard},
            response::{Failure, json_error},
        },
        writing::format::is_discord_id,
    },
};

/// Reads a member may make on a server, per minute: a page asks for about
/// fifteen, and many of them ask Discord.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(300, 60));

/// Writes a member may make on a server, per minute.
static WRITES: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

/// A member's visits to a dashboard count once an hour.
static VISITS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 3600));

/// The member on a server whose dashboard they may open, for the routes under
/// `{guild_id}`. A write also asks for the right to change the settings. The
/// others are refused before the route runs.
#[derive(Clone)]
pub struct InGuild {
    pub session: Arc<Session>,
    pub guild_id: String,
    pub access: Access,
}

/// The same gate for what belongs to the member alone: they write it whatever
/// their access.
pub struct Own(pub InGuild);

impl<S: Send + Sync> FromRequestParts<S> for InGuild {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        enter(parts, state, Access::can_manage_settings).await
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Own {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        enter(parts, state, |_| true).await.map(Self)
    }
}

/// Lets the member in, and their write when `may_write` accepts their access.
async fn enter<S: Send + Sync>(
    parts: &mut http::request::Parts,
    state: &S,
    may_write: fn(Access) -> bool,
) -> std::result::Result<InGuild, Response> {
    let SignedIn(session) = SignedIn::from_request_parts(parts, state).await?;
    let path = Path::<GuildInPath>::from_request_parts(parts, state).await;
    let Some(guild_id) = path.ok().and_then(|Path(path)| path.guild_id) else {
        return Err(closed().into_response());
    };
    // Before any question to the database or to Discord.
    let is_read = matches!(parts.method, Method::GET | Method::HEAD);
    let key = format!("{}:{guild_id}", session.user_id);
    if is_read && !READS.is_allowed(&key) {
        return Err(too_many().into_response());
    }
    let Some(engine) = parts.extensions.get::<AEngine>() else {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };

    let member = admitted(&engine.db, session, guild_id)
        .await
        .map_err(IntoResponse::into_response)?;
    if !is_read {
        if let Some(refusal) = member.refuse_write(parts, may_write, &key) {
            return Err(refusal);
        }
        if member.access == Access::BotAdmin {
            activity::record_admin_write(engine.db.clone(), &member, parts);
        }
    }
    Ok(member)
}

/// The member on `guild_id` with the access they have there now, their visit
/// counted; refused when they have none.
async fn admitted(db: &ADb, session: Arc<Session>, guild_id: String) -> Result<InGuild, Failure> {
    let access = resolve(db, &guild_id, &session.user_id)
        .await?
        .ok_or_else(closed)?;
    let member = InGuild {
        session,
        guild_id,
        access,
    };
    let key = format!("{}:{}", member.session.user_id, member.guild_id);
    if VISITS.is_allowed(&key) {
        activity::visited(db.clone(), &member);
    }
    Ok(member)
}

fn closed() -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, &t("api.forbidden_server"))
}

/// Too many reads: the member's pages ask again in a minute.
fn too_many() -> Failure {
    let why = t("api.too_many_requests_minute");
    Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why)
}

impl InGuild {
    /// The same person on another server, for a page that reads both. They go
    /// through the whole gate again, as if they had asked for it there:
    /// nothing of their access here counts. For reading only.
    pub async fn on_other_server(&self, engine: &AEngine, guild_id: &str) -> Result<Self, Failure> {
        if !is_discord_id(guild_id) {
            return Err(closed());
        }
        let key = format!("{}:{guild_id}", self.session.user_id);
        if !READS.is_allowed(&key) {
            return Err(too_many());
        }
        admitted(&engine.db, self.session.clone(), guild_id.to_string()).await
    }

    /// Why the write is refused, if it is. The page's origin is checked for the
    /// forms, which the CSRF middleware lets through without their token. `key`
    /// names the member on the server, for the limit on writes.
    fn refuse_write(
        &self,
        parts: &http::request::Parts,
        may_write: fn(Access) -> bool,
        key: &str,
    ) -> Option<Response> {
        if !is_from_dashboard(&parts.headers) {
            return Some(json_error(
                StatusCode::FORBIDDEN,
                &t("api.forbidden_origin"),
            ));
        }
        if !may_write(self.access) {
            return Some(json_error(StatusCode::FORBIDDEN, &t("api.admins_only")));
        }
        (!WRITES.is_allowed(key))
            .then(|| json_error(StatusCode::TOO_MANY_REQUESTS, &t("api.too_many_changes")))
    }
}
