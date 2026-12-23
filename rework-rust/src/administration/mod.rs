//! `/api/admin`: what only Kotbo's administrators do, on every server.
//! Each decision is logged.
pub mod accounts;
pub mod achievements;
pub mod activation_codes;
pub mod analytics;
pub mod audit_log;
pub mod banned_words;
pub mod bot_errors;
pub mod broadcast;
pub mod broadcast_media;
pub mod community_sites;
pub mod feature_pages;
pub mod maintenance;
pub mod self_hosted;
mod server_names;
pub mod servers;
pub mod whitelabel;
pub mod wrapped;

use runique::prelude::serde_json::Value;
use runique::{axum::http, prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{ActiveValue, Condition};

use crate::{
    auth::{session::Session, signed_in::SignedIn},
    common::{
        background::run_in_background,
        db::read_column,
        request::{VisitorIp, is_from_dashboard},
        response::{Failure, json_error},
        sent_values::cut,
    },
    entities::admin_audit_log,
    user::access::is_bot_admin,
};

const LONGEST_SUMMARY: usize = 500;

/// Refuses whoever doesn't administer the bot.
async fn enter(db: &ADb, session: &Session) -> Result<(), Failure> {
    if is_bot_admin(db, &session.user_id).await? {
        Ok(())
    } else {
        let why = t("api.bot_admins_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// An administrator of the bot, for the routes only they may ask. The others
/// are refused before the route runs, and before its body is read.
#[derive(Clone)]
pub struct Admin {
    session: Session,
    ip: Option<String>,
}

impl<S: Send + Sync> FromRequestParts<S> for Admin {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let SignedIn(session) = SignedIn::from_request_parts(parts, state).await?;
        let is_read = matches!(parts.method, Method::GET | Method::HEAD);
        if !is_read && !is_from_dashboard(&parts.headers) {
            let why = t("api.forbidden_origin");
            return Err(json_error(StatusCode::FORBIDDEN, &why));
        }
        let VisitorIp(ip) = VisitorIp::from_request_parts(parts, state).await?;
        let Some(engine) = parts.extensions.get::<AEngine>() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        enter(&engine.db, &session)
            .await
            .map_err(IntoResponse::into_response)?;
        Ok(Self {
            session,
            ip: ip.map(|ip| ip.to_string()),
        })
    }
}

/// A decision of an administrator, as the journal keeps it.
#[derive(Default)]
struct Decision<'a> {
    action: &'a str,
    target_type: Option<&'a str>,
    target_id: Option<&'a str>,
    summary: String,
    metadata: Option<Value>,
}

impl Decision<'_> {
    fn line(self, session: &Session) -> admin_audit_log::ActiveModel {
        admin_audit_log::ActiveModel {
            actor_id: Set(session.user_id.clone()),
            action: Set(self.action.to_string()),
            target_type: Set(self.target_type.map(str::to_string)),
            target_id: Set(self.target_id.map(str::to_string)),
            summary: Set(cut(&self.summary, LONGEST_SUMMARY).to_string()),
            metadata: Set(self.metadata),
            ..Default::default()
        }
    }
}

/// Writes the decision to the journal without making the answer wait: a
/// failure there must not undo what was decided.
fn log(db: ADb, session: &Session, decision: Decision<'_>) {
    let line = admin_audit_log::ActiveModel {
        actor_name: Set(Some(session.username.clone())),
        ..decision.line(session)
    };
    run_in_background("journal admin", async move { line.insert(&db).await });
}

impl Admin {
    /// Writes the decision to the journal before the answer, so that a journal
    /// read right after shows it. A failure there doesn't undo it either. The
    /// bot keeps the address here, and not the name.
    async fn log(&self, db: &ADb, decision: Decision<'_>) {
        self.write(db, NotSet, decision).await;
    }

    /// The same, with the name too: the bot's newer consoles keep both.
    async fn log_named(&self, db: &ADb, decision: Decision<'_>) {
        let name = Set(Some(self.session.username.clone()));
        self.write(db, name, decision).await;
    }

    async fn write(
        &self,
        db: &ADb,
        actor_name: ActiveValue<Option<String>>,
        decision: Decision<'_>,
    ) {
        let action = decision.action.to_string();
        let line = admin_audit_log::ActiveModel {
            actor_name,
            ip: Set(self.ip.clone()),
            ..decision.line(&self.session)
        };
        if let Err(error) = line.insert(db).await {
            tracing::warn!(%error, action, "journal admin : enregistrement impossible");
        }
    }
}

/// The rows after `cursor`, the last of the page before, in a list with the
/// latest first; `None` when that row was deleted since.
async fn after<E: EntityTrait>(
    db: &ADb,
    created_at: E::Column,
    id: E::Column,
    cursor: &str,
) -> Result<Option<Condition>, DbErr> {
    let last = read_column::<E, NaiveDateTime>(db, created_at, (id, cursor)).await?;
    Ok(last.map(|last| {
        Condition::any()
            .add(created_at.lt(last))
            .add(Condition::all().add(created_at.eq(last)).add(id.lt(cursor)))
    }))
}
