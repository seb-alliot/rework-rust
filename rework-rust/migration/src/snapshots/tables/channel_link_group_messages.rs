// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("channel_link_group_messages"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("groupId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sourceMessageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sourceChannelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("relayedMessageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("relayedChannelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("relayedGuildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("webhookId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("channel_link_group_messages_groupId_fkey")
                    .from(Alias::new("channel_link_group_messages"), Alias::new("groupId"))
                    .to(Alias::new("channel_link_groups"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_origin_dest_key")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("sourceMessageId"))
                    .col(Alias::new("relayedChannelId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_groupId_sourceMessageId_idx")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("sourceMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_groupId_relayedMessageId_idx")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("relayedMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_sourceChannelId_sourceMessageId_idx")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("sourceChannelId"))
                    .col(Alias::new("sourceMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_dest_lookup_idx")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("relayedChannelId"))
                    .col(Alias::new("relayedMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_messages_createdAt_idx")
                    .table(Alias::new("channel_link_group_messages"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("channel_link_group_messages"))
                    .name("channel_link_group_messages_groupId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_origin_dest_key").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_groupId_sourceMessageId_idx").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_groupId_relayedMessageId_idx").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_sourceChannelId_sourceMessageId_idx").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_dest_lookup_idx").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("channel_link_group_messages_createdAt_idx").table(Alias::new("channel_link_group_messages")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("channel_link_group_messages"))
                .to_owned())
            .await?;
        Ok(())
}
}
