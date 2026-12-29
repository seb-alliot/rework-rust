//! What each member gains in a day, for their yearly recap. Neither what the
//! staff corrects nor what goes from a member to another counts.
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Alias, ExprTrait, OnConflict};

use crate::as_column;
use base_database::db::read_column;
use entities_servers::guild;
use entities_wrapped_recaps::member_gain_daily_stat::{ActiveModel, Column, Entity};

/// The members one statement writes: a statement only takes so many values.
const MEMBERS_AT_ONCE: usize = 1000;

#[derive(Clone, Copy, Default)]
pub struct Gained {
    pub xp: i64,
    pub coins: i64,
    pub items_crafted: i64,
}

impl Gained {
    fn is_something(&self) -> bool {
        self.xp > 0 || self.coins > 0 || self.items_crafted > 0
    }
}

/// Adds `gained` to the member's day. Nothing is kept on a server that turned
/// the measures off, and a failure is only logged.
pub async fn count(db: &ADb, guild_id: &str, user_id: &str, gained: Gained) {
    if let Err(error) = add(db, guild_id, &[(user_id, gained)]).await {
        tracing::warn!(%error, guild_id, user_id, "gain du jour non compté");
    }
}

/// [`count`] for several members at once. A member named twice gets both gains.
pub async fn count_several(db: &ADb, guild_id: &str, gains: &[(&str, Gained)]) {
    if let Err(error) = add(db, guild_id, gains).await {
        let members = gains.len();
        tracing::warn!(%error, guild_id, members, "gains du jour non comptés");
    }
}

async fn add(db: &ADb, guild_id: &str, gains: &[(&str, Gained)]) -> Result<(), DbErr> {
    let mut by_member: HashMap<&str, Gained> = HashMap::new();
    for (user_id, gained) in gains.iter().filter(|(_, gained)| gained.is_something()) {
        let day = by_member.entry(*user_id).or_default();
        day.xp += gained.xp;
        day.coins += gained.coins;
        day.items_crafted += gained.items_crafted;
    }
    if by_member.is_empty() {
        return Ok(());
    }
    let owner = (guild::Column::Id, guild_id);
    let measured =
        read_column::<guild::Entity, bool>(db, guild::Column::AnalyticsEnabled, owner).await?;
    if measured != Some(true) {
        return Ok(());
    }

    let today = Utc::now().format("%Y-%m-%d").to_string();
    let mut by_member: Vec<(&str, Gained)> = by_member.into_iter().collect();
    // Always in the same order: two such writes would otherwise wait for each other.
    by_member.sort_unstable_by_key(|(user_id, _)| *user_id);
    for batch in by_member.chunks(MEMBERS_AT_ONCE) {
        let rows = batch.iter().map(|(user_id, gained)| ActiveModel {
            guild_id: Set(guild_id.to_string()),
            user_id: Set((*user_id).to_string()),
            date_key: Set(today.clone()),
            xp_gained: Set(as_column(gained.xp)),
            coins_gained: Set(as_column(gained.coins)),
            items_crafted: Set(as_column(gained.items_crafted)),
            ..Default::default()
        });
        let sum = |column: Column| {
            Expr::col((Entity, column)).add(Expr::col((Alias::new("excluded"), column)))
        };
        Entity::insert_many(rows)
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::UserId, Column::DateKey])
                    .value(Column::XpGained, sum(Column::XpGained))
                    .value(Column::CoinsGained, sum(Column::CoinsGained))
                    .value(Column::ItemsCrafted, sum(Column::ItemsCrafted))
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}
