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
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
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
                        ColumnDef::new(Alias::new("value_sum"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_telemetry_daily_stats_key")
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("page"))
                    .col(Alias::new("tab"))
                    .col(Alias::new("feature"))
                    .col(Alias::new("event"))
                    .col(Alias::new("dimension"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dashboard_telemetry_daily_stats_event_date_key")
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .col(Alias::new("event"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dashboard_telemetry_daily_stats_guild_id_date_key")
                    .table(Alias::new("dashboard_telemetry_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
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
