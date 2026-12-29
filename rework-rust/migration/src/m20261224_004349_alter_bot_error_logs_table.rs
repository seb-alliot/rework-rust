// runique: from m20261221_172249_create_bot_error_logs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("bot_error_logs"))
                    .add_column(ColumnDef::new(Alias::new("guildId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("bot_error_logs"))
                    .add_column(ColumnDef::new(Alias::new("userId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("bot_error_logs_guildId_createdAt_idx")
                    .table(Alias::new("bot_error_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "bot_error_logs",
            "bot_error_logs_guildId_createdAt_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "bot_error_logs", "userId").await?;

        runique_cli::migration::runtime::drop_column(manager, "bot_error_logs", "guildId").await?;
        Ok(())
    }
}
