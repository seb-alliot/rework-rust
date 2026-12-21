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
                    .table(Alias::new("channel_link_group_members"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("groupId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("mode"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ChannelLinkMemberMode\"").into_iden(),
                                    variants: vec![
                                        Alias::new("BOTH").into_iden(),
                                        Alias::new("SEND_ONLY").into_iden(),
                                        Alias::new("RECEIVE_ONLY").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("BOTH"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("relayMode"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ChannelLinkRelayMode\"").into_iden(),
                                    variants: vec![
                                        Alias::new("WEBHOOK").into_iden(),
                                        Alias::new("EMBED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("WEBHOOK"),
                    )
                    .col(ColumnDef::new(Alias::new("webhookId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("addedByUserId"))
                            .string()
                            .not_null(),
                    )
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
                            .name("channel_link_group_members_groupId_fkey")
                            .from(
                                Alias::new("channel_link_group_members"),
                                Alias::new("groupId"),
                            )
                            .to(Alias::new("channel_link_groups"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("channel_link_group_members_guildId_fkey")
                            .from(
                                Alias::new("channel_link_group_members"),
                                Alias::new("guildId"),
                            )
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
                    .name("channel_link_group_members_groupId_guildId_channelId_key")
                    .table(Alias::new("channel_link_group_members"))
                    .col(Alias::new("groupId"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_members_guildId_channelId_idx")
                    .table(Alias::new("channel_link_group_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_link_group_members_groupId_idx")
                    .table(Alias::new("channel_link_group_members"))
                    .col(Alias::new("groupId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("channel_link_group_members"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
