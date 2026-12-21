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
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("scope")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("visitorHash"))
                            .string()
                            .not_null(),
                    )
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
                    .name("dashboard_telemetry_visitors_key")
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .col(Alias::new("dateKey"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("scope"))
                    .col(Alias::new("visitorHash"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_telemetry_visitors_dateKey_scope_idx")
                    .table(Alias::new("dashboard_telemetry_visitors"))
                    .col(Alias::new("dateKey"))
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
