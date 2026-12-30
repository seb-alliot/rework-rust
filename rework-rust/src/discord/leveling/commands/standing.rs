//! Where a member stands: their XP, their level and their place on the server.
use runique::prelude::*;

use base_database::data_server::data_server_of;
use entities_progression::member_level::{Column, Entity, Model};
use guild_progression::levels::Curve;

pub struct Standing {
    pub xp: i64,
    pub level: i64,
    /// Since the present level began.
    pub xp_in_level: i64,
    /// From the present level to the next one.
    pub xp_asked: i64,
    pub rank: u64,
}

impl Standing {
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        user_id: &str,
        curve: &Curve,
    ) -> Result<Self, DbErr> {
        let data_id = data_server_of(db, guild_id, Entity).await;
        let data_id = data_id.as_str();
        let line = search!(Entity => GuildId eq data_id, UserId eq user_id)
            .first(db)
            .await?;
        // Members with the same XP share the best place.
        let above = match &line {
            Some(line) => search!(Entity => GuildId eq data_id, Xp gt line.xp),
            None => search!(Entity => GuildId eq data_id),
        };
        let above = above.count(db).await?;
        // Without a line, they never gained anything: not even the level no XP gives.
        let (xp, level) = line.as_ref().map_or((0, 0), |line| {
            let xp = i64::from(line.xp);
            (xp, curve.level_of(xp))
        });
        if let Some(line) = &line {
            repair(db, line, level).await;
        }

        let begun_at = curve.xp_for(level - 1);
        let xp_asked = curve.xp_for(level) - begun_at;
        Ok(Self {
            xp,
            level,
            // At the last level, XP still climbs while nothing more is asked.
            xp_in_level: Ord::min(Ord::max(0, xp - begun_at), xp_asked),
            xp_asked,
            rank: above + 1,
        })
    }
}

/// The XP decides of the level: a line that holds another one, brought from another bot,
/// say, is put right.
async fn repair(db: &ADb, line: &Model, level: i64) {
    let Ok(level) = i32::try_from(level) else {
        return;
    };
    if line.level == level {
        return;
    }
    let repaired = Entity::update_many()
        .col_expr(Column::Level, Expr::value(level))
        .filter(Column::Id.eq(line.id.as_str()))
        // Unless a gain came meanwhile, which wrote its own.
        .filter(Column::Xp.eq(line.xp))
        .exec(db)
        .await;
    if let Err(error) = repaired {
        tracing::error!(%error, line_id = line.id, "niveau non réparé");
    }
}
