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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("EventType").into_iden(),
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
                                    name: Alias::new("EventStatus").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("discord_event_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announcement_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announcement_message_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("form_id")).string().null())
                    .col(ColumnDef::new(Alias::new("trigger_type")).string().null())
                    .col(ColumnDef::new(Alias::new("trigger_value")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("trigger_status"))
                            .string()
                            .not_null()
                            .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reminder_sent_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("config")).json().null())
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
                            .name("events_guild_id_guilds_fkey")
                            .from(Alias::new("events"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("events_form_id_custom_forms_fkey")
                            .from(Alias::new("events"), Alias::new("form_id"))
                            .to(Alias::new("custom_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_events_guild_id_created_at")
                    .table(Alias::new("events"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_events_form_id")
                    .table(Alias::new("events"))
                    .col(Alias::new("form_id"))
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
