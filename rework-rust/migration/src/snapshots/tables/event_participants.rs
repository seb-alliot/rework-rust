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
                    .table(Alias::new("event_participants"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("eventId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastSolveAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_participants_eventId_fkey")
                    .from(Alias::new("event_participants"), Alias::new("eventId"))
                    .to(Alias::new("events"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_participants_guildId_userId_fkey")
                    .from(Alias::new("event_participants"), Alias::new("guildId"))
                    .from_col(Alias::new("userId"))
                    .to(Alias::new("member_profiles"), Alias::new("guildId"))
                    .to_col(Alias::new("userId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_participants_eventId_userId_key")
                    .table(Alias::new("event_participants"))
                    .col(Alias::new("eventId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_participants_guildId_userId_idx")
                    .table(Alias::new("event_participants"))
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
                    .table(Alias::new("event_participants"))
                    .name("event_participants_eventId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_participants"))
                    .name("event_participants_guildId_userId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_participants_eventId_userId_key").table(Alias::new("event_participants")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("event_participants_guildId_userId_idx").table(Alias::new("event_participants")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_participants"))
                .to_owned())
            .await?;
        Ok(())
}
}
