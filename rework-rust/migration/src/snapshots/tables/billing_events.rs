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
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("payload")).json().not_null())
                    .col(ColumnDef::new(Alias::new("error")).string().null())
                    .col(ColumnDef::new(Alias::new("received_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_events_guild_id_received_at")
                    .table(Alias::new("billing_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("received_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_events_received_at")
                    .table(Alias::new("billing_events"))
                    .col(Alias::new("received_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_billing_events_guild_id_received_at").table(Alias::new("billing_events")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_billing_events_received_at").table(Alias::new("billing_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("billing_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
