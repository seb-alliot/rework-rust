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
                    .table(Alias::new("staff_server_links"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("main_guild_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staff_guild_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("sync_mode"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("StaffServerSyncMode").into_iden(),
                                    variants: vec![
                                        Alias::new("MAIN_TO_STAFF").into_iden(),
                                        Alias::new("STAFF_TO_MAIN").into_iden(),
                                        Alias::new("BIDIRECTIONAL").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("MAIN_TO_STAFF"),
                    )
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("simple_staff_role_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("main_log_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staff_log_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("modlog_mirror_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sanction_report_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("internal_report_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("recruitment_alert_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("recruitment_on_staff_server"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staff_recruitment_category_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("onboarding_invite_enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("onboarding_invite_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("offboarding_alert_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_by_user_id"))
                            .string()
                            .not_null(),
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
                            .name("staff_server_links_main_guild_id_guilds_fkey")
                            .from(
                                Alias::new("staff_server_links"),
                                Alias::new("main_guild_id"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_server_links_staff_guild_id_guilds_fkey")
                            .from(
                                Alias::new("staff_server_links"),
                                Alias::new("staff_guild_id"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_server_links_hierarchy_id_staff_hierarchies_fkey")
                            .from(Alias::new("staff_server_links"), Alias::new("hierarchy_id"))
                            .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_links_key")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("main_guild_id"))
                    .col(Alias::new("staff_guild_id"))
                    .col(Alias::new("hierarchy_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_links_main_guild_id")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("main_guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_links_staff_guild_id")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("staff_guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_links_enabled")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_links_hierarchy_id")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("hierarchy_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("staff_server_links"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
