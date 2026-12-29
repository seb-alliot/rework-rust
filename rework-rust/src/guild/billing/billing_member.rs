//! Who sees the billing of a server, and who changes it.
//!
//! Whoever pays is alone in charge of it, even without any right left on the server;
//! while nobody pays, its administrators are. The staff only reads it, when the server
//! opened it to them.
use std::sync::Arc;

use runique::{axum::http, prelude::*, translation::t};

use base_auth::{session::Session, signed_in::SignedIn};
use base_discord::{
    rights::permissions::{BAN_MEMBERS, KICK_MEMBERS, MODERATE_MEMBERS},
    server_content::server,
};
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, is_from_dashboard},
    response::Failure,
};
use entities_servers::guild;
use guild_core::access::InGuild;

/// What a member may read of the billing of a server, per minute: every page asks for
/// the alert.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(300, 60));

/// A member who may read the billing of the server.
pub struct BillingMember {
    pub session: Arc<Session>,
    pub guild_id: String,
    pub can_manage: bool,
    pub is_payer: bool,
    pub is_open_to_staff: bool,
}

/// One who may change it: the others are refused before the route runs.
pub struct Manager(pub BillingMember);

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

impl BillingMember {
    async fn of(
        engine: &AEngine,
        session: Arc<Session>,
        guild_id: String,
    ) -> Result<Self, Failure> {
        let user_id = session.user_id.as_str();
        if !READS.is_allowed(&format!("{user_id}:{guild_id}")) {
            let status = StatusCode::TOO_MANY_REQUESTS;
            return Err(refused(status, "api.too_many_requests_minute"));
        }
        let (server, member) = tokio::try_join!(
            server::server(&guild_id),
            server::member(&guild_id, user_id)
        )?;
        let server = (*server)
            .as_ref()
            .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.server_not_found"))?;
        let member = (*member)
            .as_ref()
            .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.bday_not_member"))?;

        let rules: Option<(Option<String>, bool, Option<String>)> =
            guild::Entity::find_by_id(guild_id.as_str())
                .select_only()
                .columns([
                    guild::Column::BillingOwnerId,
                    guild::Column::BillingStaffAccess,
                    guild::Column::ModeratorRoleId,
                ])
                .into_tuple()
                .one(&engine.db)
                .await?;
        let (payer, is_open_to_staff, moderator_role) = rules.unwrap_or_default();
        let payer = payer.filter(|payer| !payer.is_empty());

        let is_payer = payer.as_deref() == Some(user_id);
        let is_admin = server.is_admin(member);
        let can_manage = if payer.is_some() { is_payer } else { is_admin };
        let is_staff = || {
            is_admin
                || moderator_role.is_some_and(|role| member.has_role(&role))
                || [MODERATE_MEMBERS, BAN_MEMBERS, KICK_MEMBERS]
                    .into_iter()
                    .any(|right| server.grants(member, right))
        };
        if !can_manage && !(is_open_to_staff && is_staff()) {
            return Err(refused(StatusCode::FORBIDDEN, "api.billing_admins_only"));
        }
        Ok(Self {
            session,
            guild_id,
            can_manage,
            is_payer,
            is_open_to_staff,
        })
    }

    /// Who opens a page of the server.
    pub async fn on_page(engine: &AEngine, member: &InGuild) -> Result<Self, Failure> {
        let session = Arc::clone(&member.session);
        Self::of(engine, session, member.guild_id.clone()).await
    }

    pub fn user_id(&self) -> &str {
        &self.session.user_id
    }

    /// The same member, for a write.
    pub fn managing(self) -> Result<Manager, Failure> {
        if self.can_manage {
            return Ok(Manager(self));
        }
        let status = StatusCode::FORBIDDEN;
        Err(refused(status, "api.billing_change_admins_only"))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for BillingMember {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let SignedIn(session) = SignedIn::from_request_parts(parts, state).await?;
        let path = Path::<GuildInPath>::from_request_parts(parts, state).await;
        let Some(guild_id) = path.ok().and_then(|Path(path)| path.guild_id) else {
            let unknown = refused(StatusCode::NOT_FOUND, "api.server_not_found");
            return Err(unknown.into_response());
        };
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        Self::of(&engine, session, guild_id)
            .await
            .map_err(IntoResponse::into_response)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Manager {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        if !is_from_dashboard(&parts.headers) {
            let foreign = refused(StatusCode::FORBIDDEN, "api.forbidden_origin");
            return Err(foreign.into_response());
        }
        BillingMember::from_request_parts(parts, state)
            .await?
            .managing()
            .map_err(IntoResponse::into_response)
    }
}
