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
                    .table(Alias::new("bot_instance_stats"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("botClientId"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("botName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("botAvatarUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboardUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("guildCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("userCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("version")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isSelfHosted"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("machineFingerprint"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstSeenAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lastPingAt"))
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
                    .name("bot_instance_stats_machineFingerprint_idx")
                    .table(Alias::new("bot_instance_stats"))
                    .col(Alias::new("machineFingerprint"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("bot_instance_stats"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
