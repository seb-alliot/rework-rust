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
                    .table(Alias::new("ban_appeal_sanctions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("appeal_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanction_id")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("sanction_type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("BanAppealSanctionSanctionType").into_iden(),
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
                        ColumnDef::new(Alias::new("sanction_reason"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sanction_created_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("moderator_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("moderator_tag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("member_statement"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("outcome"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("AppealItemOutcome").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("UPHELD").into_iden(),
                                        Alias::new("ARCHIVED").into_iden(),
                                        Alias::new("DELETED").into_iden(),
                                        Alias::new("LOCKED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(ColumnDef::new(Alias::new("outcome_note")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("decided_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decided_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decided_by_tag")).string().null())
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
                            .name("ban_appeal_sanctions_appeal_id_ban_appeals_fkey")
                            .from(Alias::new("ban_appeal_sanctions"), Alias::new("appeal_id"))
                            .to(Alias::new("ban_appeals"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_sanctions_sanction_id_sanctions_fkey")
                            .from(
                                Alias::new("ban_appeal_sanctions"),
                                Alias::new("sanction_id"),
                            )
                            .to(Alias::new("sanctions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_sanctions_guild_id_guilds_fkey")
                            .from(Alias::new("ban_appeal_sanctions"), Alias::new("guild_id"))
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
                    .name("idx_ban_appeal_sanctions_appeal_id")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("appeal_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ban_appeal_sanctions_guild_id_outcome")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("outcome"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ban_appeal_sanctions_sanction_id")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("sanction_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("ban_appeal_sanctions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
