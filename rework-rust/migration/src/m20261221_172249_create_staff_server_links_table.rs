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
                        ColumnDef::new(Alias::new("mainGuildId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staffGuildId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("syncMode"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"StaffServerSyncMode\"").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("simpleStaffRoleId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("mainLogChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staffLogChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("modlogMirrorChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sanctionReportChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("internalReportChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("recruitmentAlertChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("recruitmentOnStaffServer"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staffRecruitmentCategoryId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("onboardingInviteEnabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("onboardingInviteChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("offboardingAlertChannelId"))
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
                        ColumnDef::new(Alias::new("createdByUserId"))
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
                            .name("staff_server_links_mainGuildId_fkey")
                            .from(Alias::new("staff_server_links"), Alias::new("mainGuildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_server_links_staffGuildId_fkey")
                            .from(Alias::new("staff_server_links"), Alias::new("staffGuildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_server_links_hierarchyId_fkey")
                            .from(Alias::new("staff_server_links"), Alias::new("hierarchyId"))
                            .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_links_mainGuildId_staffGuildId_hierarchyId_key")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("mainGuildId"))
                    .col(Alias::new("staffGuildId"))
                    .col(Alias::new("hierarchyId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_links_mainGuildId_idx")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("mainGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_links_staffGuildId_idx")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("staffGuildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_server_links_enabled_idx")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_server_links_hierarchyId")
                    .table(Alias::new("staff_server_links"))
                    .col(Alias::new("hierarchyId"))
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
