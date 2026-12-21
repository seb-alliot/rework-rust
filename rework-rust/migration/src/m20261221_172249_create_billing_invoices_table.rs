// runique: from none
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
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("customerId")).string().null())
                    .col(ColumnDef::new(Alias::new("subscriptionId")).string().null())
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null())
                    .col(ColumnDef::new(Alias::new("interval")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("currency"))
                            .string()
                            .not_null()
                            .default("eur"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("subtotalCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discountCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("taxCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("totalCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("amountPaidCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("amountRefundedCents"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("periodStart")).date_time().null())
                    .col(ColumnDef::new(Alias::new("periodEnd")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("issuedAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("paidAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("ingestedBy"))
                            .string()
                            .not_null()
                            .default("webhook"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_invoices_guildId_issuedAt_idx")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("issuedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_invoices_issuedAt_idx")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("issuedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_invoices_status_idx")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_invoices_subscriptionId_idx")
                    .table(Alias::new("billing_invoices"))
                    .col(Alias::new("subscriptionId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("billing_invoices"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
