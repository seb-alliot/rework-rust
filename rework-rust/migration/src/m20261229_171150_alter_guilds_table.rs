// runique: from m20261229_012228_alter_guilds_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "guilds", "translationEnabled")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "defaultTranslateTo")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guilds", "codePoliceEnabled")
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("codePoliceEnabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("defaultTranslateTo"))
                            .string()
                            .not_null()
                            .default("FR"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guilds"))
                    .add_column(
                        ColumnDef::new(Alias::new("translationEnabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
