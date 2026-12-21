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
                    .table(Alias::new("wrapped_snapshots"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("year")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("schemaVersion"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("route"))
                            .string()
                            .not_null()
                            .default("full"),
                    )
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(
                        ColumnDef::new(Alias::new("sizeBytes"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("durationMs")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("computedAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("frozenAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("shareToken"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("sharedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("revokedAt")).date_time().null())
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("userId"))
                            .col(Alias::new("year"))
                            .col(Alias::new("kind")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_snapshots_year_kind_frozenAt_idx")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("year"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("frozenAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_snapshots_year_kind_computedAt_idx")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("year"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("computedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_snapshots_userId_year_idx")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("year"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("wrapped_snapshots"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
