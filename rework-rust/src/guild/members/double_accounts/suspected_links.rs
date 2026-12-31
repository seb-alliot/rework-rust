//! Two accounts that look like one member's, left for the staff to decide: the pending
//! links of the page.
// Bot: altAccountService.ts, `proposeLink`.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::ConnectionTrait,
};

use super::pairing::Pair;
use base_database::db::now;
use entities_sanctions::linked_account::{
    ActiveModel, Column, Entity, LinkedAccountStatus, LinkedAccountType,
};

/// Leaves a link the staff already decided, or still has to, as it is.
pub async fn propose<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    pair: &Pair,
    reason: &str,
    evidence: Value,
) -> Result<(), DbErr> {
    let [first, second] = pair.accounts();
    Entity::insert_many([ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user1_id: Set(first.to_string()),
        user2_id: Set(second.to_string()),
        kind: Set(LinkedAccountType::Automatic),
        status: Set(LinkedAccountStatus::Pending),
        reason: Set(Some(reason.to_string())),
        metadata: Set(Some(evidence)),
        linked_by_user_id: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
    }])
    .on_conflict_do_nothing_on([Column::GuildId, Column::User1Id, Column::User2Id])
    .exec_without_returning(db)
    .await?;
    Ok(())
}
