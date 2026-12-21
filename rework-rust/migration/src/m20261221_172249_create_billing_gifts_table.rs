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
                    .table(Alias::new("billing_gifts"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("code"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null())
                    .col(ColumnDef::new(Alias::new("months")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("purchasedById"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("purchasedFromGuildId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("targetGuildId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("source"))
                            .string()
                            .not_null()
                            .default("PURCHASE_CODE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("stripeSessionId"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("amountCents")).integer().null())
                    .col(ColumnDef::new(Alias::new("paidAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("redeemedByGuildId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("redeemedById")).string().null())
                    .col(ColumnDef::new(Alias::new("redeemedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("note")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_gifts_purchasedById_createdAt_idx")
                    .table(Alias::new("billing_gifts"))
                    .col(Alias::new("purchasedById"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_gifts_targetGuildId_idx")
                    .table(Alias::new("billing_gifts"))
                    .col(Alias::new("targetGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_gifts_redeemedByGuildId_idx")
                    .table(Alias::new("billing_gifts"))
                    .col(Alias::new("redeemedByGuildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("billing_gifts")).to_owned())
            .await?;
        Ok(())
    }
}
