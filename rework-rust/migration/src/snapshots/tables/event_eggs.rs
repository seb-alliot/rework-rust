// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("event_eggs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("eventId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("golden")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("foundById")).string().null())
                    .col(ColumnDef::new(Alias::new("foundAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("closedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_eggs_eventId_fkey")
                    .from(Alias::new("event_eggs"), Alias::new("eventId"))
                    .to(Alias::new("events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_eggs_eventId_createdAt_idx")
                    .table(Alias::new("event_eggs"))
                    .col(Alias::new("eventId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_eggs_closedAt_expiresAt_idx")
                    .table(Alias::new("event_eggs"))
                    .col(Alias::new("closedAt"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_eggs"))
                    .name("event_eggs_eventId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_eggs_eventId_createdAt_idx").table(Alias::new("event_eggs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("event_eggs_closedAt_expiresAt_idx").table(Alias::new("event_eggs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_eggs"))
                .to_owned())
            .await?;
        Ok(())
}
}
