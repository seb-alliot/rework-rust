//! The gate of `/api/dashboard/guilds/{guild_id}/*`.
use std::sync::Arc;

use runique::translation::t;
use runique::{axum::http, prelude::*, utils::aliases::ADb};

use super::{Access, activity, resolve_with_setup};
use crate::features::sections::admins_only;
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, is_from_dashboard},
    response::Failure,
};
use base_writing::format::is_discord_id;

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

/// Left in the request by the gate when the server is still being set up: its pages lead
/// to the setup (`Visit` of the dashboard's frame), its API answers as usual.
#[derive(Clone, Copy)]
pub struct BeingSetUp;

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
    let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };

    let (member, is_being_set_up) = admitted(&engine.db, session, guild_id, &key)
        .await
        .map_err(IntoResponse::into_response)?;
    if is_being_set_up {
        parts.extensions.insert(BeingSetUp);
    }
    if !is_read {
        if let Some(refusal) = member.refuse_write(parts, may_write, &key) {
            return Err(refusal.into_response());
        }
        if member.access == Access::BotAdmin {
            activity::record_admin_write(engine.db.clone(), &member, parts);
        }
    }
    Ok(member)
}

/// The member on `guild_id` with the access they have there now, their visit
/// counted under `key`, and whether the server is still being set up; refused when they
/// have none.
async fn admitted(
    db: &ADb,
    session: Arc<Session>,
    guild_id: String,
    key: &str,
) -> Result<(InGuild, bool), Failure> {
    let (access, is_being_set_up) = resolve_with_setup(db, &guild_id, &session.user_id).await?;
    let access = access.ok_or_else(closed)?;
    let member = InGuild {
        session,
        guild_id,
        access,
    };
    if VISITS.is_allowed(key) {
        activity::visited(db.clone(), &member);
    }
    Ok((member, is_being_set_up))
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
        Self::reading(engine, Arc::clone(&self.session), guild_id).await
    }

    /// Who is signed in, on the server a route names elsewhere than in its path. For
    /// reading only.
    pub async fn reading(
        engine: &AEngine,
        session: Arc<Session>,
        guild_id: &str,
    ) -> Result<Self, Failure> {
        if !is_discord_id(guild_id) {
            return Err(closed());
        }
        let key = format!("{}:{guild_id}", session.user_id);
        if !READS.is_allowed(&key) {
            return Err(too_many());
        }
        let admitted = admitted(&engine.db, session, guild_id.to_string(), &key);
        admitted.await.map(|(member, _)| member)
    }

    /// The same person on another server, for what a page of this one writes there: an
    /// administrator's gesture. `sent` is the write, its method and its address on the
    /// API of `guild_id`, with the headers of the page. Its whole gate is passed again:
    /// their access there, the page's origin, the limit on writes and the log of the bot's
    /// administrators.
    pub async fn writing_on(
        &self,
        engine: &AEngine,
        guild_id: &str,
        sent: &http::request::Parts,
    ) -> Result<Self, Failure> {
        self.sending_to(engine, guild_id, sent, Access::can_manage_settings)
            .await
    }

    /// The same for a write some members make without the right to change the settings:
    /// its route checks what they may do.
    pub async fn own_writing_on(
        &self,
        engine: &AEngine,
        guild_id: &str,
        sent: &http::request::Parts,
    ) -> Result<Own, Failure> {
        let member = self.sending_to(engine, guild_id, sent, |_| true).await?;
        Ok(Own(member))
    }

    async fn sending_to(
        &self,
        engine: &AEngine,
        guild_id: &str,
        sent: &http::request::Parts,
        may_write: fn(Access) -> bool,
    ) -> Result<Self, Failure> {
        if guild_id == self.guild_id {
            // The gate of the page already counted and logged this write.
            return if may_write(self.access) {
                Ok(self.clone())
            } else {
                Err(admins_only())
            };
        }
        if !is_discord_id(guild_id) {
            return Err(closed());
        }
        let key = format!("{}:{guild_id}", self.session.user_id);
        let session = Arc::clone(&self.session);
        let (member, _) = admitted(&engine.db, session, guild_id.to_string(), &key).await?;
        if let Some(refusal) = member.refuse_write(sent, may_write, &key) {
            return Err(refusal);
        }
        if member.access == Access::BotAdmin {
            activity::record_admin_write(engine.db.clone(), &member, sent);
        }
        Ok(member)
    }

    /// Why the write is refused, if it is. The page's origin is checked for the
    /// forms, which the CSRF middleware lets through without their token. `key`
    /// names the member on the server, for the limit on writes.
    fn refuse_write(
        &self,
        parts: &http::request::Parts,
        may_write: fn(Access) -> bool,
        key: &str,
    ) -> Option<Failure> {
        if !is_from_dashboard(&parts.headers) {
            let why = t("api.forbidden_origin");
            return Some(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
        if !may_write(self.access) {
            return Some(admins_only());
        }
        let why = || Failure::refused(StatusCode::TOO_MANY_REQUESTS, &t("api.too_many_changes"));
        (!WRITES.is_allowed(key)).then(why)
    }
}
