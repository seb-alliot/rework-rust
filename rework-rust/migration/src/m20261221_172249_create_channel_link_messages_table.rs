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
                    .table(Alias::new("channel_link_messages"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("channelLinkId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sourceMessageId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sourceChannelId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayedMessageId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayedChannelId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("webhookId")).string().null())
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
                    .name("channel_link_messages_channelLinkId_sourceMessageId_key")
                    .table(Alias::new("channel_link_messages"))
                    .col(Alias::new("channelLinkId"))
                    .col(Alias::new("sourceMessageId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_messages_sourceChannelId_sourceMessageId_idx")
                    .table(Alias::new("channel_link_messages"))
                    .col(Alias::new("sourceChannelId"))
                    .col(Alias::new("sourceMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_messages_relayedChannelId_relayedMessageId_idx")
                    .table(Alias::new("channel_link_messages"))
                    .col(Alias::new("relayedChannelId"))
                    .col(Alias::new("relayedMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_messages_createdAt_idx")
                    .table(Alias::new("channel_link_messages"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("channel_link_messages"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
