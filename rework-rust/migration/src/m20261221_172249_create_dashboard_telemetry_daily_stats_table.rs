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
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("page")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("tab"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(Alias::new("feature"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(ColumnDef::new(Alias::new("event")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("dimension"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(
                        ColumnDef::new(Alias::new("count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("valueSum"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("dateKey"))
                            .col(Alias::new("guildId"))
                            .col(Alias::new("page"))
                            .col(Alias::new("tab"))
                            .col(Alias::new("feature"))
                            .col(Alias::new("event"))
                            .col(Alias::new("dimension")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_telemetry_daily_stats_event_dateKey_idx")
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .col(Alias::new("event"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_telemetry_daily_stats_guildId_dateKey_idx")
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
