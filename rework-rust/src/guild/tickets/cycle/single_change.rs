//! A step of a ticket written once: of two people at once, one goes on.
use runique::{prelude::*, sea_orm::Condition};

use base_database::db::now;
use entities_support::ticket::{ActiveModel, Column, Entity, Model};

/// Writes `change` while the ticket has the status it was read with; gives it as it is now,
/// `None` when somebody changed it first.
pub(super) async fn change(
    db: &ADb,
    before: &Model,
    change: ActiveModel,
) -> Result<Option<Model>, DbErr> {
    change_while(db, before, Condition::all(), change).await
}

/// [`change`], while `still` holds too.
pub(super) async fn change_while(
    db: &ADb,
    before: &Model,
    still: Condition,
    mut change: ActiveModel,
) -> Result<Option<Model>, DbErr> {
    change.updated_at = Set(now());
    let written = Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(before.id.as_str()))
        .filter(Column::Status.eq(before.status.clone()))
        .filter(still)
        .exec(db)
        .await?;
    if written.rows_affected == 0 {
        return Ok(None);
    }
    let changed = search!(Entity => Id eq before.id.as_str())
        .first(db)
        .await?;
    // Read again, it lost the server it was found from: an old row doesn't say it.
    Ok(changed.map(|mut changed| {
        changed.origin_guild_id.clone_from(&before.origin_guild_id);
        changed
    }))
}
