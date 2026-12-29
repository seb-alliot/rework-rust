// runique: from m20261221_172249_create_custom_event_registrations_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("custom_event_registrations"))
                    .add_column(
                        ColumnDef::new(Alias::new("pendingMemberIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "custom_event_registrations",
            "pendingMemberIds",
        )
        .await?;
        Ok(())
    }
}
