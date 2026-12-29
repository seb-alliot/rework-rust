// runique: from m20261221_172249_create_sanctions_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("sanctions"))
                    .add_column(ColumnDef::new(Alias::new("originGuildId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("sanctions"))
                    .add_column(ColumnDef::new(Alias::new("groupId")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_guildId_groupId_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("groupId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "sanctions",
            "sanctions_guildId_groupId_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "sanctions", "groupId").await?;

        runique_cli::migration::runtime::drop_column(manager, "sanctions", "originGuildId").await?;
        Ok(())
    }
}
