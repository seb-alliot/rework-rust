// runique: from m20261221_172249_create_staff_reminders_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("staff_reminders"))
                    .add_column(ColumnDef::new(Alias::new("repeat")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("staff_reminders"))
                    .add_column(ColumnDef::new(Alias::new("repeatFrom")).date_time().null())
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(manager, "staff_reminders", "repeatFrom")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "staff_reminders", "repeat").await?;
        Ok(())
    }
}
