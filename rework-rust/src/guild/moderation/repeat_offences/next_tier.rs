//! The sanction the next offence of a member leads to.
// Bot: sanctionTableService.ts, `getNextTierInfo`.
use runique::prelude::*;

use super::tables::{ShownTable, ShownTier, all_tables};
use crate::applied_sanctions::warnings::Rules;
use entities_sanctions::sanction;

pub struct Next {
    pub table_id: String,
    pub table_name: String,
    pub level: i64,
    /// `None` when the table has no tier; past the last one, the last one.
    pub tier: Option<ShownTier>,
}

/// The table called `name`, whatever its case.
pub fn named(tables: Vec<ShownTable>, name: &str) -> Option<ShownTable> {
    let name = name.to_lowercase();
    tables
        .into_iter()
        .find(|table| table.name.to_lowercase() == name)
}

/// One level above the sanctions the member already got under this table, or the level
/// `forced`. `None` when the server has no table of this name.
pub async fn next(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    table_name: &str,
    forced: Option<i64>,
) -> Result<Option<Next>, DbErr> {
    let Some(table) = named(all_tables(db, data_id).await?, table_name) else {
        return Ok(None);
    };
    let level = match forced.filter(|level| *level > 0) {
        Some(level) => level,
        None => {
            let mut given = search!(sanction::Entity =>
                GuildId eq data_id, TargetUserId eq user_id,
                SanctionTableId eq table.id.as_str());
            if !Rules::of(db, guild_id).await?.count_archived_in_warn_score {
                given = given.filter(sanction::Column::ArchivedAt.is_null());
            }
            i64::try_from(given.count(db).await?).map_or(i64::MAX, |count| count + 1)
        }
    };
    let mut tiers = table.tiers;
    let reached = tiers.iter().position(|tier| i64::from(tier.level) == level);
    let tier = match reached {
        Some(place) => Some(tiers.swap_remove(place)),
        None => tiers.pop(),
    };
    Ok(Some(Next {
        table_id: table.id,
        table_name: table.name,
        level,
        tier,
    }))
}
