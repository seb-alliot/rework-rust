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
                    .table(Alias::new("outgoing_webhook_deliveries"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("webhookId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("event")).string().not_null())
                    .col(ColumnDef::new(Alias::new("payload")).json().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("PENDING"))
                    .col(ColumnDef::new(Alias::new("attempts")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("nextAttemptAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("responseStatus")).integer().null())
                    .col(ColumnDef::new(Alias::new("responseBody")).string().null())
                    .col(ColumnDef::new(Alias::new("durationMs")).integer().null())
                    .col(ColumnDef::new(Alias::new("deliveredAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("outgoing_webhook_deliveries_webhookId_fkey")
                    .from(Alias::new("outgoing_webhook_deliveries"), Alias::new("webhookId"))
                    .to(Alias::new("outgoing_webhooks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("outgoing_webhook_deliveries_webhookId_createdAt_idx")
                    .table(Alias::new("outgoing_webhook_deliveries"))
                    .col(Alias::new("webhookId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("outgoing_webhook_deliveries_status_nextAttemptAt_idx")
                    .table(Alias::new("outgoing_webhook_deliveries"))
                    .col(Alias::new("status"))
                    .col(Alias::new("nextAttemptAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("outgoing_webhook_deliveries_guildId_createdAt_idx")
                    .table(Alias::new("outgoing_webhook_deliveries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("outgoing_webhook_deliveries"))
                    .name("outgoing_webhook_deliveries_webhookId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("outgoing_webhook_deliveries_webhookId_createdAt_idx").table(Alias::new("outgoing_webhook_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("outgoing_webhook_deliveries_status_nextAttemptAt_idx").table(Alias::new("outgoing_webhook_deliveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("outgoing_webhook_deliveries_guildId_createdAt_idx").table(Alias::new("outgoing_webhook_deliveries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("outgoing_webhook_deliveries"))
                .to_owned())
            .await?;
        Ok(())
}
}
