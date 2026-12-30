//! Taking away the pinned messages whose last day has come (`expireStickies`). Their
//! settings stay, off.
use runique::{aliases::ADb, prelude::*};

use super::{kept::forget, posting::take_away};
use base_database::db::now;
use entities_channels::sticky_message::{ActiveModel, Column, Entity, Model};

/// Those to take away now, on all the servers.
pub async fn due(db: &ADb) -> Result<Vec<Model>, DbErr> {
    search!(Entity => Enabled eq true, ExpiresAt lte now())
        .all(db)
        .await
}

/// Turns `sticky` off and takes its message away, unless the staff put its end off
/// meanwhile.
pub async fn end(engine: &AEngine, sticky: &Model) -> Result<(), DbErr> {
    let db = &engine.db;
    let turned_off = Entity::update_many()
        .set(ActiveModel {
            enabled: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(sticky.id.as_str()))
        .filter(Column::Enabled.eq(true))
        .filter(Column::ExpiresAt.lte(now()))
        .exec_with_returning(db)
        .await?;
    let Some(sticky) = turned_off.first() else {
        return Ok(());
    };
    forget(engine, &sticky.guild_id).await;
    let Some(message_id) = &sticky.last_message_id else {
        return Ok(());
    };
    take_away(sticky).await;
    Entity::update_many()
        .set(ActiveModel {
            last_message_id: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(sticky.id.as_str()))
        // Turned on again and posted meanwhile, it shows another.
        .filter(Column::LastMessageId.eq(message_id.as_str()))
        .exec(db)
        .await?;
    forget(engine, &sticky.guild_id).await;
    Ok(())
}
