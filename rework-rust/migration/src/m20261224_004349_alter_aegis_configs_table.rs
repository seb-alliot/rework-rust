// runique: from m20261221_172249_create_aegis_configs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("aegis_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("analyzedUntil"))
                            .date_time()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("aegis_configs"))
                    .add_column(ColumnDef::new(Alias::new("historySync")).json().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("aegis_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("analyzeToxicity"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("aegis_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("analyzeEmotions"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("aegis_configs"))
                    .add_column(
                        ColumnDef::new(Alias::new("analyzeTopics"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "aegis_configs", "analyzeTopics")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "aegis_configs", "analyzeEmotions")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "aegis_configs", "analyzeToxicity")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "aegis_configs", "historySync")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "aegis_configs", "analyzedUntil")
            .await?;
        Ok(())
    }
}
