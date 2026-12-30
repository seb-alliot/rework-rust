//! The messages of the sanctioned, taken as evidence: found in the channels, then
//! written in transcripts.
//!
//! It stands between the moderation and the transcripts of the tickets, which don't know
//! each other.
// Bot: modules/sanctions.ts, evidence.ts.
mod discord_reading;
pub mod messages;
mod routes;
mod shown_message;
pub mod transcripts;

use runique::{prelude::*, translation::t};

use base_web::response::Failure;
use entities_sanctions::sanction;
use guild_core::{access::InGuild, network::data_server_of};

pub use routes::routes;

/// The most messages taken for a sanction.
pub const MOST_MESSAGES: usize = 200;

/// The sanction the evidence is for: only who gave it, or an administrator, looks for
/// some.
async fn sanction_for(db: &ADb, member: &InGuild, id: &str) -> Result<sanction::Model, Failure> {
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    let found = search!(sanction::Entity => Id eq id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.evidence_sanction_unknown"))?;
    let is_own = found.moderator_user_id == member.session.user_id;
    if !is_own && !member.access.can_manage_settings() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.evidence_moderator_only",
        ));
    }
    Ok(found)
}

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}
