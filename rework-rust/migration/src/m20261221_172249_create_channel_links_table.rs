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
                    .table(Alias::new("channel_links"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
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
                        ColumnDef::new(Alias::new("targetGuildId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("targetChannelId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("direction"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ChannelLinkDirection\"").into_iden(),
                                    variants: vec![
                                        Alias::new("BIDIRECTIONAL").into_iden(),
                                        Alias::new("UNIDIRECTIONAL").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("BIDIRECTIONAL"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("sourceRelayMode"),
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
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("targetRelayMode"),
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
                    .col(
                        ColumnDef::new(Alias::new("sourceWebhookId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("targetWebhookId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayText"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayImages"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayEmbeds"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayReactions"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayEdits"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayDeletes"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayThreads"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayPolls"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relayPins"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updateTopic"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdByUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdByGuildId"))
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
                            .name("channel_links_sourceGuildId_fkey")
                            .from(Alias::new("channel_links"), Alias::new("sourceGuildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("channel_links_targetGuildId_fkey")
                            .from(Alias::new("channel_links"), Alias::new("targetGuildId"))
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
                    .name("channel_links_sourceGuildId_sourceChannelId_targetGuildId_t_key")
                    .table(Alias::new("channel_links"))
                    .col(Alias::new("sourceGuildId"))
                    .col(Alias::new("sourceChannelId"))
                    .col(Alias::new("targetGuildId"))
                    .col(Alias::new("targetChannelId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_links_sourceGuildId_sourceChannelId_idx")
                    .table(Alias::new("channel_links"))
                    .col(Alias::new("sourceGuildId"))
                    .col(Alias::new("sourceChannelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_links_targetGuildId_targetChannelId_idx")
                    .table(Alias::new("channel_links"))
                    .col(Alias::new("targetGuildId"))
                    .col(Alias::new("targetChannelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_links_enabled_idx")
                    .table(Alias::new("channel_links"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("channel_links")).to_owned())
            .await?;
        Ok(())
    }
}
