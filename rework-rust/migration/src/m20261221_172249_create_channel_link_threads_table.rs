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
                    .table(Alias::new("channel_link_threads"))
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
                        ColumnDef::new(Alias::new("sourceThreadId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sourceGuildId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayedThreadId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayedGuildId"))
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
                    .name("channel_link_threads_channelLinkId_sourceThreadId_key")
                    .table(Alias::new("channel_link_threads"))
                    .col(Alias::new("channelLinkId"))
                    .col(Alias::new("sourceThreadId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_threads_channelLinkId_relayedThreadId_idx")
                    .table(Alias::new("channel_link_threads"))
                    .col(Alias::new("channelLinkId"))
                    .col(Alias::new("relayedThreadId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("channel_link_threads"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
