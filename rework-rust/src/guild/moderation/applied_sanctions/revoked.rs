//! Ending a sanction before its time, from the case of the member.
// Bot: interactionHandler.ts, `revoke` of the case; sanctionLift.ts.
use runique::prelude::*;

use super::linked_accounts::{lift, lift_one};
use base_database::db::now;
use base_web::response::Failure;
use entities_sanctions::sanction::{ActiveModel, Column, Entity, SanctionStatus};
use guild_core::network::data_server_of;

/// Lifts the sanction on Discord, with all those of its group, then closes it. `false` when
/// it still runs: one already closed, or gone, is revoked.
pub async fn revoke(
    db: &ADb,
    guild_id: &str,
    sanction_id: &str,
    note: &str,
) -> Result<bool, Failure> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let running = || {
        search!(Entity =>
            Id eq sanction_id, GuildId eq data_id.as_str(), Status eq SanctionStatus::Active)
    };
    let Some(sanction) = running().first(db).await? else {
        return Ok(true);
    };
    if let Some(group_id) = &sanction.group_id {
        lift(db, guild_id, &data_id, group_id, note).await?;
        return Ok(running().first(db).await?.is_none());
    }
    lift_one(db, guild_id, &data_id, &sanction, note).await?;
    let closed = ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(closed)
        .filter(Column::Id.eq(sanction_id))
        .exec(db)
        .await?;
    Ok(true)
}
