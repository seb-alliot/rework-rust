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
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("year")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("schema_version"))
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
                        ColumnDef::new(Alias::new("size_bytes"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("duration_ms")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("computed_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("frozen_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("share_token"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("shared_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("revoked_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wrapped_snapshots_guild_id_user_id_year_kind_uniq")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("year"))
                    .col(Alias::new("kind"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wrapped_snapshots_year_kind_frozen_at")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("year"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("frozen_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wrapped_snapshots_year_kind_computed_at")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("year"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("computed_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wrapped_snapshots_user_id_year")
                    .table(Alias::new("wrapped_snapshots"))
                    .col(Alias::new("user_id"))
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
