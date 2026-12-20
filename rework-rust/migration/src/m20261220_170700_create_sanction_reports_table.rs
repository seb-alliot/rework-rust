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
                    .table(Alias::new("sanction_reports"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanction_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("staff_pseudo"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("incident_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("member_pseudo"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("member_reference"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("sanction_type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("SanctionReportSanctionType").into_iden(),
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
                        ColumnDef::new(Alias::new("sanction_duration_label"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("broken_rules"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("detailed_reason"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("evidence_links"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("additional_notes"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_by_user_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("created_by_tag")).string().null())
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
                            .name("sanction_reports_guild_id_guilds_fkey")
                            .from(Alias::new("sanction_reports"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("sanction_reports_sanction_id_sanctions_fkey")
                            .from(Alias::new("sanction_reports"), Alias::new("sanction_id"))
                            .to(Alias::new("sanctions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_reports_guild_id_created_at")
                    .table(Alias::new("sanction_reports"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_reports_guild_id_sanction_type")
                    .table(Alias::new("sanction_reports"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("sanction_type"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_reports_sanction_id")
                    .table(Alias::new("sanction_reports"))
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
                    .table(Alias::new("sanction_reports"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
