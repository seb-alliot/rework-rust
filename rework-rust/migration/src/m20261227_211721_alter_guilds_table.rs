// runique: waiting migrate up
// runique: from m20261224_004349_alter_guilds_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("guilds_billingOwnerId_idx")
                    .table(Alias::new("guilds"))
                    .col(Alias::new("billingOwnerId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(manager, "guilds", "guilds_billingOwnerId_idx").await?;
        Ok(())
    }
}
