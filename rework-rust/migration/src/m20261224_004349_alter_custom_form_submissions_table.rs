// runique: from m20261221_172249_create_custom_form_submissions_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("custom_form_submissions"))
                    .add_column(ColumnDef::new(Alias::new("originGuildId")).string().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "custom_form_submissions",
            "originGuildId",
        )
        .await?;
        Ok(())
    }
}
