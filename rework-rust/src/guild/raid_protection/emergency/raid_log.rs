//! The raids a server went through, for its recap of the year: one starts with the raid
//! mode or with the second level of Shield, and ends once both are over. No member is
//! named there.
// Bot: raidLogService.ts, `syncRaidLog`.
use runique::prelude::*;

use base_database::db::{now, read_column};
use entities_protection::raid_protection_config::Model;
use entities_servers::guild;
use entities_wrapped_recaps::shield_raid_log::{ActiveModel, Column, Entity};

/// The level of Shield from which a raid is under way; the first is the worst.
const SERIOUS: i32 = 2;

/// Brings the raid under way to what the settings say. Never gets in the way of the
/// protection.
pub(crate) async fn follow(db: &ADb, settings: &Model) {
    if let Err(error) = align(db, settings).await {
        let guild_id = &settings.guild_id;
        tracing::error!(%error, guild_id, "journal des raids non tenu");
    }
}

async fn align(db: &ADb, settings: &Model) -> Result<(), DbErr> {
    let guild_id = settings.guild_id.as_str();
    let level = settings.shield_level;
    let under_way = search!(Entity => GuildId eq guild_id, EndedAt isnull)
        .first(db)
        .await?;
    if !settings.raid_mode_active && level > SERIOUS {
        if let Some(raid) = under_way {
            let mut raid: ActiveModel = raid.into();
            raid.ended_at = Set(Some(now()));
            raid.update(db).await?;
        }
        return Ok(());
    }
    if let Some(raid) = under_way {
        if level < raid.shield_level {
            let mut raid: ActiveModel = raid.into();
            raid.shield_level = Set(level);
            raid.update(db).await?;
        }
        return Ok(());
    }

    let id = (guild::Column::Id, guild_id);
    let is_counted: Option<bool> =
        read_column::<guild::Entity, _>(db, guild::Column::AnalyticsEnabled, id).await?;
    if is_counted != Some(true) {
        return Ok(());
    }
    let reason = match (settings.raid_mode_active, settings.raid_mode_manual) {
        (true, true) => "MANUAL",
        (true, false) => "AUTO",
        (false, _) => "SHIELD",
    };
    ActiveModel {
        guild_id: Set(guild_id.to_string()),
        reason: Set(reason.to_string()),
        action: Set(settings.anti_raid_action.clone()),
        shield_level: Set(level),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Counts who was turned away on arrival in the raid under way, if there is one.
pub(crate) async fn count_refusal(db: &ADb, guild_id: &str) {
    use runique::sea_orm::ExprTrait;

    let one_more = Expr::col(Column::RefusedCount).add(1);
    let counted = Entity::update_many()
        .col_expr(Column::RefusedCount, one_more)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::EndedAt.is_null())
        .exec(db)
        .await;
    if let Err(error) = counted {
        tracing::error!(%error, guild_id, "arrivée refusée non comptée");
    }
}
