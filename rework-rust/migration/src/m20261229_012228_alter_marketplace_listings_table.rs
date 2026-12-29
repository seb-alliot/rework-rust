// runique: from m20261221_172249_create_marketplace_listings_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("marketplace_listings"))
                    .add_column(ColumnDef::new(Alias::new("buyoutPrice")).integer().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "marketplace_listings",
            "buyoutPrice",
        )
        .await?;
        Ok(())
    }
}
