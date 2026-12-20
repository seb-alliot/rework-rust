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
                    .table(Alias::new("emoji_ban_rules"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().null())
                    .col(ColumnDef::new(Alias::new("icon_url")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("action"))
                            .string()
                            .not_null()
                            .default("DELETE"),
                    )
                    .col(ColumnDef::new(Alias::new("duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("created_by")).string().null())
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
                    .name("emoji_ban_rules_guild_id_kind_key_uniq")
                    .table(Alias::new("emoji_ban_rules"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_emoji_ban_rules_guild_id")
                    .table(Alias::new("emoji_ban_rules"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("emoji_ban_rules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
