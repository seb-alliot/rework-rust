// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_enum_type(
            manager,
            "\"QuestType\"",
            &[
                "SEND_MESSAGES",
                "VOICE_MINUTES",
                "REACT_MESSAGES",
                "WIN_GAME",
                "EARN_COINS",
                "GIVE_REP",
                "CREATE_THREADS",
                "REPLY_MESSAGES",
            ],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_enum_type(manager, "\"QuestType\"").await?;
        Ok(())
    }
}
