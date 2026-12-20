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
                    .table(Alias::new("analytics_daily_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dimension")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bucket")).string().not_null())
                    .col(ColumnDef::new(Alias::new("metrics")).json().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_daily_snapshots_date_key_dimension_bucket_uniq")
                    .table(Alias::new("analytics_daily_snapshots"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("dimension"))
                    .col(Alias::new("bucket"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_analytics_daily_snapshots_dimension_date_key")
                    .table(Alias::new("analytics_daily_snapshots"))
                    .col(Alias::new("dimension"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("analytics_daily_snapshots_date_key_dimension_bucket_uniq").table(Alias::new("analytics_daily_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_analytics_daily_snapshots_dimension_date_key").table(Alias::new("analytics_daily_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("analytics_daily_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
