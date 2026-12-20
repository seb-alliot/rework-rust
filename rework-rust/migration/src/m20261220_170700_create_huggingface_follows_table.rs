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
                    .table(Alias::new("huggingface_follows"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("discord_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("mention")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(ColumnDef::new(Alias::new("last_commit_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("last_created_at"))
                            .timestamp_with_time_zone()
                            .null(),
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
                    .foreign_key(
                        ForeignKey::create()
                            .name("huggingface_follows_guild_id_guilds_fkey")
                            .from(Alias::new("huggingface_follows"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("huggingface_follows_guild_id_kind_target_uniq")
                    .table(Alias::new("huggingface_follows"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("target"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_huggingface_follows_kind_target")
                    .table(Alias::new("huggingface_follows"))
                    .col(Alias::new("kind"))
                    .col(Alias::new("target"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("huggingface_follows"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
