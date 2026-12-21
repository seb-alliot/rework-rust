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
                    .table(Alias::new("billing_consents"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("checkoutSessionId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("discordUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("documentVersion"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("termsAcceptedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("withdrawalWaivedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("plan")).string().null())
                    .col(ColumnDef::new(Alias::new("interval")).string().null())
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
                    .name("billing_consents_guildId_createdAt_idx")
                    .table(Alias::new("billing_consents"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("billing_consents_discordUserId_idx")
                    .table(Alias::new("billing_consents"))
                    .col(Alias::new("discordUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("billing_consents"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
