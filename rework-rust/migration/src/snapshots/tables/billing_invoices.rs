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
                    .table(Alias::new("billing_invoices"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("customer_id")).string().null())
                    .col(ColumnDef::new(Alias::new("subscription_id")).string().null())
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null())
                    .col(ColumnDef::new(Alias::new("interval")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(ColumnDef::new(Alias::new("currency")).string().not_null().default("eur"))
                    .col(ColumnDef::new(Alias::new("subtotal_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("discount_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tax_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("amount_paid_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("amount_refunded_cents")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("period_start")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("period_end")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("issued_at")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("paid_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("ingested_by")).string().not_null().default("webhook"))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_invoices_guild_id_issued_at")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("issued_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_invoices_issued_at")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("issued_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_invoices_status")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_billing_invoices_subscription_id")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("subscription_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_billing_invoices_guild_id_issued_at").table(Alias::new("billing_invoices")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_billing_invoices_issued_at").table(Alias::new("billing_invoices")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_billing_invoices_status").table(Alias::new("billing_invoices")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_billing_invoices_subscription_id").table(Alias::new("billing_invoices")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("billing_invoices"))
                .to_owned())
            .await?;
        Ok(())
}
}
