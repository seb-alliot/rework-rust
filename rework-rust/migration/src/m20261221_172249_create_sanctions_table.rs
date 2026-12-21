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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"SanctionType\"").into_iden(),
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
                                    name: Alias::new("\"SanctionStatus\"").into_iden(),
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
                        ColumnDef::new(Alias::new("targetUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("targetTag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("moderatorUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("moderatorTag")).string().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("durationSeconds"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("nextActionAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("weight"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(ColumnDef::new(Alias::new("resolvedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("resolutionNote")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("lastReportReminderAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("managerReportEscalatedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealable"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealLockedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealLockedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealLockReason"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("archivedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("archivedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("archiveReason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("sanctionTableId"))
                            .string()
                            .null(),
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
                            .name("sanctions_sanctionTableId_fkey")
                            .from(Alias::new("sanctions"), Alias::new("sanctionTableId"))
                            .to(Alias::new("sanction_tables"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanctions_guildId_fkey")
                            .from(Alias::new("sanctions"), Alias::new("guildId"))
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
                    .name("sanctions_guildId_createdAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_guildId_status_type_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("type"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_guildId_archivedAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("archivedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_guildId_targetUserId_archivedAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("targetUserId"))
                    .col(Alias::new("archivedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_status_nextActionAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("nextActionAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_sanctionTableId_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("sanctionTableId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("sanctions_targetUserId_createdAt_idx")
                    .table(Alias::new("sanctions"))
                    .col(Alias::new("targetUserId"))
                    .col(Alias::new("createdAt"))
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
