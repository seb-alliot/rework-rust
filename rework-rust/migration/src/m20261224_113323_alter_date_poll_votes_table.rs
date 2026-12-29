// runique: from m20261224_004349_create_date_poll_votes_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("date_poll_votes"))
                    .add_column(
                        ColumnDef::new(Alias::new("yes"))
                            .array(ColumnType::DateTime)
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("date_poll_votes"))
                    .add_column(
                        ColumnDef::new(Alias::new("maybe"))
                            .array(ColumnType::DateTime)
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "date_poll_votes", "maybe").await?;

        runique_cli::migration::runtime::drop_column(manager, "date_poll_votes", "yes").await?;
        Ok(())
    }
}
