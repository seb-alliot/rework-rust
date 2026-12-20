//! The gate of `/api/dashboard/guilds/{guild_id}/*`.
use runique::{axum::http, prelude::*};

use super::{Access, activity, resolve};
use crate::{
    auth::{session::Session, signed_in::SignedIn},
    common::{
        limits::rate_limiter,
        request::{GuildInPath, is_from_dashboard},
        response::json_error,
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
pub struct InGuild {
    pub session: Session,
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
    let closed = || {
        json_error(
            StatusCode::FORBIDDEN,
            "Accès refusé au dashboard pour ce serveur.",
        )
    };
    let path = Path::<GuildInPath>::from_request_parts(parts, state).await;
    let Some(guild_id) = path.ok().and_then(|Path(path)| path.guild_id) else {
        return Err(closed());
    };
    // Before any question to the database or to Discord.
    let is_read = matches!(parts.method, Method::GET | Method::HEAD);
    if is_read && !READS.is_allowed(&format!("{}:{guild_id}", session.user_id)) {
        return Err(too_many());
    }
    let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
        return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
    };

    let access = resolve(&engine.db, &guild_id, &session.user_id)
        .await
        .map_err(IntoResponse::into_response)?
        .ok_or_else(closed)?;
    let member = InGuild {
        session,
        guild_id,
        access,
    };
    if VISITS.is_allowed(&member.rate_limit_key()) {
        activity::visited(engine.db.clone(), &member);
    }
    if !is_read {
        if let Some(refusal) = member.refuse_write(parts, may_write) {
            return Err(refusal);
        }
        if access == Access::BotAdmin {
            activity::written(engine.db.clone(), &member, parts);
        }
    }
    Ok(member)
}

/// Too many reads: the member's pages ask again in a minute.
fn too_many() -> Response {
    json_error(
        StatusCode::TOO_MANY_REQUESTS,
        "Trop de requêtes en peu de temps. Réessayez dans une minute.",
    )
}

impl InGuild {
    fn rate_limit_key(&self) -> String {
        format!("{}:{}", self.session.user_id, self.guild_id)
    }

    /// Why the write is refused, if it is. The page's origin is checked for the
    /// forms, which the CSRF middleware lets through without their token.
    fn refuse_write(
        &self,
        parts: &http::request::Parts,
        may_write: fn(Access) -> bool,
    ) -> Option<Response> {
        if !is_from_dashboard(&parts.headers) {
            return Some(json_error(StatusCode::FORBIDDEN, "Origine refusée"));
        }
        if !may_write(self.access) {
            return Some(json_error(
                StatusCode::FORBIDDEN,
                "Action réservée aux administrateurs du dashboard.",
            ));
        }
        (!WRITES.is_allowed(&self.rate_limit_key())).then(|| {
            json_error(
                StatusCode::TOO_MANY_REQUESTS,
                "Trop de modifications en peu de temps. Réessayez dans une minute.",
            )
        })
    }
}
