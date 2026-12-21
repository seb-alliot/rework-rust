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
                    .table(Alias::new("billing_trials"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("discordUserId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guildId"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("plan")).string().not_null())
                    .col(ColumnDef::new(Alias::new("interval")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("checkoutSessionId"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("subscriptionId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("reservedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("startedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("referralCode")).string().null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_trials_guildId_idx")
                    .table(Alias::new("billing_trials"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_trials_referralCode_idx")
                    .table(Alias::new("billing_trials"))
                    .col(Alias::new("referralCode"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("billing_trials")).to_owned())
            .await?;
        Ok(())
    }
}
