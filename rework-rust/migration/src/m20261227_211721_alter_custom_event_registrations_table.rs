// runique: from m20261224_004349_alter_custom_event_registrations_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "custom_event_registrations",
            "custom_event_registrations_eventId_idx",
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("custom_event_registrations_eventId_idx")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("eventId"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
