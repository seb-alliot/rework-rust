// runique: from m20261224_004349_alter_sanctions_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("sanctions_guildId_moderatorUserId_createdAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("moderatorUserId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "sanctions",
            "sanctions_guildId_moderatorUserId_createdAt_idx",
        )
        .await?;
        Ok(())
    }
}
