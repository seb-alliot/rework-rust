//! The links nobody used in time.
// Bot: securityVerificationService.ts, `cleanupExpiredVerifications`.
use runique::prelude::*;

use base_database::db::now;
use discord_shared::checks::failures::Failed;
use entities_protection::security_verification::{ActiveModel, Column, Entity, VerificationStatus};

pub async fn end_old_ones(engine: &AEngine) -> Result<(), Failed> {
    let ended = ActiveModel {
        status: Set(VerificationStatus::Expired),
        ..Default::default()
    };
    let ended = Entity::update_many()
        .set(ended)
        .filter(Column::Status.eq(VerificationStatus::Pending))
        .filter(Column::ExpiresAt.lt(now()))
        .exec(&*engine.db)
        .await?;
    if ended.rows_affected > 0 {
        tracing::info!(count = ended.rows_affected, "vérifications expirées closes");
    }
    Ok(())
}
