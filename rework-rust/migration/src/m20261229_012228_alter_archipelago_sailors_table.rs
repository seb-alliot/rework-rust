// runique: from m20261224_004349_create_archipelago_sailors_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("archipelago_sailors"))
                    .add_column(
                        ColumnDef::new(Alias::new("hunts"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("archipelago_sailors"))
                    .add_column(
                        ColumnDef::new(Alias::new("contracts"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "archipelago_sailors", "contracts")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "archipelago_sailors", "hunts")
            .await?;
        Ok(())
    }
}
