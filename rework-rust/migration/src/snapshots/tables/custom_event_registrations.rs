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
                    .table(Alias::new("custom_event_registrations"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("eventId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("formData")).json().null())
                    .col(ColumnDef::new(Alias::new("seed")).integer().null())
                    .col(ColumnDef::new(Alias::new("teamName")).string().null())
                    .col(ColumnDef::new(Alias::new("teamMemberIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("pendingMemberIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("custom_event_registrations_eventId_fkey")
                    .from(Alias::new("custom_event_registrations"), Alias::new("eventId"))
                    .to(Alias::new("events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_event_registrations_eventId_userId_key")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("eventId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_event_registrations_eventId_idx")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("eventId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_event_registrations_guildId_userId_idx")
                    .table(Alias::new("custom_event_registrations"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("custom_event_registrations"))
                    .name("custom_event_registrations_eventId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("custom_event_registrations_eventId_userId_key").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("custom_event_registrations_eventId_idx").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("custom_event_registrations_guildId_userId_idx").table(Alias::new("custom_event_registrations")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("custom_event_registrations"))
                .to_owned())
            .await?;
        Ok(())
}
}
