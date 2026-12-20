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
                    .col(ColumnDef::new(Alias::new("group_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("source_thread_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("source_guild_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("source_channel_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayed_thread_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayed_guild_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayed_channel_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("webhook_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("channel_link_group_threads_group_id_channel_link_groups_fkey")
                            .from(
                                Alias::new("channel_link_group_threads"),
                                Alias::new("group_id"),
                            )
                            .to(Alias::new("channel_link_groups"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_threads_origin_dest_key")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("group_id"))
                    .col(Alias::new("source_thread_id"))
                    .col(Alias::new("relayed_channel_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_link_group_threads_group_id_source_thread_id")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("group_id"))
                    .col(Alias::new("source_thread_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_link_group_threads_group_id_relayed_thread_id")
                    .table(Alias::new("channel_link_group_threads"))
                    .col(Alias::new("group_id"))
                    .col(Alias::new("relayed_thread_id"))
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
