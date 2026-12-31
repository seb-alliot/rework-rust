//! The assaults a potion adds to the raid under way (`rpgRaidService.ts`).
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use base_database::db::{create_or_change, now};
use entities_games::{
    rpg_raid::{Column as Raid, Entity as Raids},
    rpg_raid_bonus::{ActiveModel, Column, Entity},
};
use guild_progression::refusals::{Refusal, Stopped};

const OPEN: &str = "OPEN";

/// Adds up to `wanted` assaults, and says how many held under the limit of the raid. Done
/// while the player is held, so that two potions drunk at once can't go over it.
pub(super) async fn add(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    wanted: i32,
) -> Result<i32, Stopped> {
    let raid = search!(Raids => GuildId eq data_id, Status eq OPEN, desc OpensAt)
        .into_select()
        .select_only()
        .columns([Raid::Id, Raid::ClosesAt, Raid::BoughtAssaultsMax])
        .into_tuple::<(String, NaiveDateTime, i32)>()
        .one(transaction)
        .await?;
    let Some((raid_id, _, most)) = raid.filter(|(_, closes_at, _)| *closes_at > now()) else {
        return Err(Refusal::of("y2_raid_potion_no_raid", &[]).into());
    };
    if most <= 0 {
        return Err(Refusal::of("y2_raid_no_extra", &[]).into());
    }
    let bought: Option<i32> = search!(Entity => RaidId eq raid_id.as_str(), UserId eq user_id)
        .into_select()
        .select_only()
        .column(Column::ExtraAssaults)
        .into_tuple()
        .one(transaction)
        .await?;
    let bought = bought.unwrap_or(0);
    let granted = Ord::min(wanted, most.saturating_sub(bought));
    if granted <= 0 {
        let limit = [("max", i64::from(most))];
        return Err(Refusal::counting("y2_raid_extra_spent", &limit).into());
    }
    let row = ActiveModel {
        raid_id: Set(raid_id),
        user_id: Set(user_id.to_string()),
        extra_assaults: Set(bought + granted),
        ..Default::default()
    };
    create_or_change(transaction, row, &[Column::RaidId, Column::UserId]).await?;
    Ok(granted)
}
