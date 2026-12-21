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
                    .table(Alias::new("channel_link_group_threads"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("groupId")).string().not_null())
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
                        ColumnDef::new(Alias::new("sourceChannelId"))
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
                    .foreign_key(
                        ForeignKey::create()
                            .name("channel_link_group_threads_groupId_fkey")
                            .from(
                                Alias::new("channel_link_group_threads"),
                                Alias::new("groupId"),
                            )
                            .to(Alias::new("channel_link_groups"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_threads_origin_dest_key")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("sourceThreadId"))
                    .col(Alias::new("relayedChannelId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_threads_groupId_sourceThreadId_idx")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("sourceThreadId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_threads_groupId_relayedThreadId_idx")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("groupId"))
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
                    .table(Alias::new("channel_link_group_threads"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
