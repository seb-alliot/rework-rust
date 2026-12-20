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
                    .table(Alias::new("sanctions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("SanctionType").into_iden(),
                                    variants: vec![
                                        Alias::new("WARN").into_iden(),
                                        Alias::new("KICK").into_iden(),
                                        Alias::new("TIMEOUT").into_iden(),
                                        Alias::new("TEMP_BAN").into_iden(),
                                        Alias::new("BAN").into_iden(),
                                        Alias::new("SOFTBAN").into_iden(),
                                        Alias::new("JAIL").into_iden(),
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
                                    name: Alias::new("SanctionStatus").into_iden(),
                                    variants: vec![
                                        Alias::new("ACTIVE").into_iden(),
                                        Alias::new("RESOLVED").into_iden(),
                                        Alias::new("FAILED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("ACTIVE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("target_user_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("target_tag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("moderator_user_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("moderator_tag")).string().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("duration_seconds"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expires_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("next_action_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("weight"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("resolved_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("resolution_note"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_report_reminder_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("manager_report_escalated_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealable"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_locked_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_locked_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_lock_reason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("archived_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("archived_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("archive_reason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("sanction_table_id"))
                            .string()
                            .null(),
                    )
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
                            .name("sanctions_sanction_table_id_sanction_tables_fkey")
                            .from(Alias::new("sanctions"), Alias::new("sanction_table_id"))
                            .to(Alias::new("sanction_tables"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanctions_guild_id_guilds_fkey")
                            .from(Alias::new("sanctions"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_guild_id_created_at")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_guild_id_status_kind")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .col(Alias::new("kind"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_guild_id_archived_at")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("archived_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_guild_id_target_user_id_archived_at")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("target_user_id"))
                    .col(Alias::new("archived_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_status_next_action_at")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("next_action_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_sanction_table_id")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("sanction_table_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanctions_target_user_id_created_at")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("target_user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("sanctions")).to_owned())
            .await?;
        Ok(())
    }
}
