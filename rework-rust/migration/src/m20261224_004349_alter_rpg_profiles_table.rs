// runique: from m20261221_172249_create_rpg_profiles_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("rpg_profiles"))
                    .add_column(ColumnDef::new(Alias::new("heroCape")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("rpg_profiles"))
                    .add_column(ColumnDef::new(Alias::new("heroCrest")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("rpg_profiles"))
                    .add_column(ColumnDef::new(Alias::new("heroHeadgear")).string().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "rpg_profiles", "heroHeadgear")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "rpg_profiles", "heroCrest").await?;

        runique_cli::migration::runtime::drop_column(manager, "rpg_profiles", "heroCape").await?;
        Ok(())
    }
}
