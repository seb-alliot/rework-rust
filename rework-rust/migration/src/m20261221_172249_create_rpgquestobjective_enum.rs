// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_enum_type(
            manager,
            "\"RpgQuestObjective\"",
            &[
                "MONSTER_KILLS",
                "BOSS_KILLS",
                "RAID_ASSAULTS",
                "RAID_DAMAGE",
                "ITEMS_LOOTED",
                "FISH_CAUGHT",
                "ITEMS_CRAFTED",
                "UPGRADES_SUCCEEDED",
                "SHOP_PURCHASES",
                "BLACK_MARKET_PURCHASES",
                "COINS_SPENT",
                "ADVENTURES_COMPLETED",
                "DAILY_CLAIMS",
                "TOWER_FLOORS",
                "TOWER_MONSTER_KILLS",
                "TOWER_BOSS_KILLS",
                "SEND_MESSAGES",
                "REPLY_MESSAGES",
                "VOICE_MINUTES",
                "REACT_MESSAGES",
                "CREATE_THREADS",
                "GIVE_REP",
                "WIN_GAME",
                "EARN_COINS",
                "GIVEAWAYS_JOINED",
                "GIVEAWAYS_WON",
                "LEVEL_REACHED",
                "XP_EARNED",
                "ACTIVE_STREAK",
                "ACTIVE_DAYS",
                "INVITES",
                "TICKETS_OPENED",
                "SUGGESTIONS_SENT",
                "QUESTS_COMPLETED",
            ],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_enum_type(manager, "\"RpgQuestObjective\"").await?;
        Ok(())
    }
}
