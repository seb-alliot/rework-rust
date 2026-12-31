//! Forgetting the roles kept for too long, and those of the servers that gave it up.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::now;
use discord_shared::failures::Failed;
use entities_protection::{
    member_role_snapshot::{Column, Entity},
    raid_protection_config as settings,
};

pub async fn forget_old_ones(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let keeping: Vec<(String, i32)> = settings::Entity::find()
        .select_only()
        .columns([
            settings::Column::GuildId,
            settings::Column::RolePersistMaxDays,
        ])
        .filter(settings::Column::RolePersistEnabled.eq(true))
        .into_tuple()
        .all(db)
        .await?;
    let mut forgotten = 0;
    for (guild_id, most_days) in &keeping {
        let oldest = now() - TimeDelta::days((*most_days).into());
        let old = Entity::delete_many()
            .filter(Column::GuildId.eq(guild_id.as_str()))
            .filter(Column::LeftAt.lt(oldest));
        forgotten += old.exec(db).await?.rows_affected;
    }
    let ids = keeping.iter().map(|(guild_id, _)| guild_id.as_str());
    let given_up = Entity::delete_many().filter(Column::GuildId.is_not_in(ids));
    forgotten += given_up.exec(db).await?.rows_affected;
    if forgotten > 0 {
        tracing::info!(forgotten, "rôles de membres partis oubliés");
    }
    Ok(())
}
