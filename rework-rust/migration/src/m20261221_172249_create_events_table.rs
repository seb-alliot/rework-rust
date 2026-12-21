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
                    .table(Alias::new("events"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"EventType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("QUIZ").into_iden(),
                                        Alias::new("CTF").into_iden(),
                                        Alias::new("CUSTOM").into_iden(),
                                        Alias::new("TOURNAMENT").into_iden(),
                                        Alias::new("ADVENT").into_iden(),
                                        Alias::new("EGG_HUNT").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"EventStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("DRAFT").into_iden(),
                                        Alias::new("PUBLISHED").into_iden(),
                                        Alias::new("ONGOING").into_iden(),
                                        Alias::new("COMPLETED").into_iden(),
                                        Alias::new("CANCELLED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("DRAFT"),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("discordEventId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("announcementChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announcementMessageId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("formId")).string().null())
                    .col(ColumnDef::new(Alias::new("triggerType")).string().null())
                    .col(ColumnDef::new(Alias::new("triggerValue")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("triggerStatus"))
                            .string()
                            .not_null()
                            .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reminderSentAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("config")).json().null())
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
                            .name("events_guildId_fkey")
                            .from(Alias::new("events"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("events_formId_fkey")
                            .from(Alias::new("events"), Alias::new("formId"))
                            .to(Alias::new("custom_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("events_guildId_createdAt_idx")
                    .table(Alias::new("events"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_events_formId")
                    .table(Alias::new("events"))
                    .col(Alias::new("formId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("events")).to_owned())
            .await?;
        Ok(())
    }
}
