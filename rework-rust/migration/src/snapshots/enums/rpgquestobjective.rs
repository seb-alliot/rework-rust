use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("RpgQuestObjective"))
                    .values([Alias::new("MONSTER_KILLS"), Alias::new("BOSS_KILLS"), Alias::new("RAID_ASSAULTS"), Alias::new("RAID_DAMAGE"), Alias::new("ITEMS_LOOTED"), Alias::new("FISH_CAUGHT"), Alias::new("ITEMS_CRAFTED"), Alias::new("UPGRADES_SUCCEEDED"), Alias::new("SHOP_PURCHASES"), Alias::new("BLACK_MARKET_PURCHASES"), Alias::new("COINS_SPENT"), Alias::new("ADVENTURES_COMPLETED"), Alias::new("DAILY_CLAIMS"), Alias::new("TOWER_FLOORS"), Alias::new("TOWER_MONSTER_KILLS"), Alias::new("TOWER_BOSS_KILLS"), Alias::new("ARCHIPELAGO_CELLS"), Alias::new("ARCHIPELAGO_ISLANDS"), Alias::new("ARCHIPELAGO_KRAKEN_HITS"), Alias::new("ARCHIPELAGO_FOES"), Alias::new("ARCHIPELAGO_RAIDERS"), Alias::new("SEND_MESSAGES"), Alias::new("REPLY_MESSAGES"), Alias::new("VOICE_MINUTES"), Alias::new("REACT_MESSAGES"), Alias::new("CREATE_THREADS"), Alias::new("GIVE_REP"), Alias::new("WIN_GAME"), Alias::new("EARN_COINS"), Alias::new("GIVEAWAYS_JOINED"), Alias::new("GIVEAWAYS_WON"), Alias::new("LEVEL_REACHED"), Alias::new("XP_EARNED"), Alias::new("ACTIVE_STREAK"), Alias::new("ACTIVE_DAYS"), Alias::new("INVITES"), Alias::new("TICKETS_OPENED"), Alias::new("SUGGESTIONS_SENT"), Alias::new("QUESTS_COMPLETED")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("RpgQuestObjective"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
