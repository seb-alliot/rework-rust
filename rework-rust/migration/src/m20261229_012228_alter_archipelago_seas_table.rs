// runique: from m20261224_004349_create_archipelago_seas_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("archipelago_seas"))
                    .add_column(ColumnDef::new(Alias::new("raidNotice")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("archipelago_seas"))
                    .add_column(ColumnDef::new(Alias::new("pillagedOn")).string().null())
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "archipelago_seas", "krakenHits")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("archipelago_seas"))
                    .add_column(
                        ColumnDef::new(Alias::new("krakenHits"))
                            .array(ColumnType::Integer)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "archipelago_seas", "pillagedOn")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "archipelago_seas", "raidNotice")
            .await?;
        Ok(())
    }
}
