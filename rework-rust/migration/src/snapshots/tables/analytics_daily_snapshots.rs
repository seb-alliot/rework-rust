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
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dimension")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bucket")).string().not_null())
                    .col(ColumnDef::new(Alias::new("metrics")).json().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_daily_snapshots_dateKey_dimension_bucket_key")
                    .table(Alias::new("analytics_daily_snapshots"))
                    .col(Alias::new("dateKey"))
                    .col(Alias::new("dimension"))
                    .col(Alias::new("bucket"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("analytics_daily_snapshots_dimension_dateKey_idx")
                    .table(Alias::new("analytics_daily_snapshots"))
                    .col(Alias::new("dimension"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("analytics_daily_snapshots_dateKey_dimension_bucket_key").table(Alias::new("analytics_daily_snapshots")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("analytics_daily_snapshots_dimension_dateKey_idx").table(Alias::new("analytics_daily_snapshots")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("analytics_daily_snapshots"))
                .to_owned())
            .await?;
        Ok(())
}
}
