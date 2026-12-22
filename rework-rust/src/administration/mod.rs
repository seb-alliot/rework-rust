//! `/api/admin`: what only Kotbo's administrators do, on every server.
//! Each decision is logged.
pub mod broadcast_media;
pub mod community_sites;

use runique::{prelude::*, translation::t, utils::aliases::ADb};
use serde_json::Value;

use crate::{
    auth::session::Session,
    common::{background::run_in_background, response::Failure},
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

/// A decision of an administrator, as the journal keeps it.
struct Decision<'a> {
    action: &'a str,
    target_type: &'a str,
    target_id: &'a str,
    summary: String,
    metadata: Option<Value>,
}

/// Writes the decision to the journal without making the answer wait: a
/// failure there must not undo what was decided.
fn log(db: ADb, session: &Session, decision: Decision<'_>) {
    let line = admin_audit_log::ActiveModel {
        actor_id: Set(session.user_id.clone()),
        actor_name: Set(Some(session.username.clone())),
        action: Set(decision.action.to_string()),
        target_type: Set(Some(decision.target_type.to_string())),
        target_id: Set(Some(decision.target_id.to_string())),
        summary: Set(decision.summary.chars().take(LONGEST_SUMMARY).collect()),
        metadata: Set(decision.metadata),
        ..Default::default()
    };
    run_in_background("journal admin", async move { line.insert(&db).await });
}
