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
                    .table(Alias::new("tag_automod_events"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("tag_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("tag")).string().null())
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rule_id")).string().null())
                    .col(ColumnDef::new(Alias::new("wave_id")).string().null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null())
                    .col(ColumnDef::new(Alias::new("detail")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("due_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("escalate_action"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("escalate_duration_min"))
                            .integer()
                            .null(),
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
                    .name("idx_tag_automod_events_guild_id_created_at")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tag_automod_events_guild_id_tag_guild_id")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("tag_guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tag_automod_events_status_due_at")
                    .table(Alias::new("tag_automod_events"))
                    .col(Alias::new("status"))
                    .col(Alias::new("due_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("tag_automod_events"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
