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
                    .table(Alias::new("billing_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("payload")).json().not_null())
                    .col(ColumnDef::new(Alias::new("error")).string().null())
                    .col(ColumnDef::new(Alias::new("receivedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_events_guildId_receivedAt_idx")
                    .table(Alias::new("billing_events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("receivedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_events_receivedAt_idx")
                    .table(Alias::new("billing_events"))
                    .col(Alias::new("receivedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("billing_events_guildId_receivedAt_idx").table(Alias::new("billing_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("billing_events_receivedAt_idx").table(Alias::new("billing_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("billing_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
