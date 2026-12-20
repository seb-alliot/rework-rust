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
                        ColumnDef::new(Alias::new("bot_client_id"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("bot_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bot_avatar_url")).string().null())
                    .col(ColumnDef::new(Alias::new("dashboard_url")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("guild_count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("user_count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("version")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("is_self_hosted"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("machine_fingerprint"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("first_seen_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_ping_at"))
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
                    .name("idx_bot_instance_stats_machine_fingerprint")
                    .table(Alias::new("bot_instance_stats"))
                    .col(Alias::new("machine_fingerprint"))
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
