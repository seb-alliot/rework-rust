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
                    .table(Alias::new("youtube_channel_follows"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("channel_name"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discord_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("mention")).string().null())
                    .col(ColumnDef::new(Alias::new("live_message")).string().null())
                    .col(ColumnDef::new(Alias::new("video_message")).string().null())
                    .col(ColumnDef::new(Alias::new("short_message")).string().null())
                    .col(ColumnDef::new(Alias::new("last_live_id")).string().null())
                    .col(ColumnDef::new(Alias::new("last_video_id")).string().null())
                    .col(ColumnDef::new(Alias::new("last_short_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("recent_video_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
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
                            .name("youtube_channel_follows_guild_id_guilds_fkey")
                            .from(
                                Alias::new("youtube_channel_follows"),
                                Alias::new("guild_id"),
                            )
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
                    .name("youtube_channel_follows_guild_id_channel_id_uniq")
                    .table(Alias::new("youtube_channel_follows"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("youtube_channel_follows"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
