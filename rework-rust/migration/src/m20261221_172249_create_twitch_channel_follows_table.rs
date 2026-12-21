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
                    .table(Alias::new("twitch_channel_follows"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("streamerName"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("streamerId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("discordChannelId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("mention")).string().null())
                    .col(ColumnDef::new(Alias::new("liveMessage")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isLive"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("lastStreamId")).string().null())
                    .col(ColumnDef::new(Alias::new("liveMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("liveChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("liveTitle")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("liveStartedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("offlineAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("twitch_channel_follows_guildId_fkey")
                            .from(Alias::new("twitch_channel_follows"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("twitch_channel_follows_guildId_streamerName_key")
                    .table(Alias::new("twitch_channel_follows"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("streamerName"))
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
                    .table(Alias::new("twitch_channel_follows"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
