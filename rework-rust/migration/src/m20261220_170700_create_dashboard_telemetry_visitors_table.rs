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
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("scope")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("visitor_hash"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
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
                    .name("dashboard_telemetry_visitors_key")
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("scope"))
                    .col(Alias::new("visitor_hash"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dashboard_telemetry_visitors_date_key_scope")
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("scope"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
