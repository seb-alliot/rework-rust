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
                    .table(Alias::new("admin_permission_requests"))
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
                                    name: Alias::new("\"AdminPermissionRequestType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("ROLE_CREATE").into_iden(),
                                        Alias::new("ROLE_PERMISSION_EDIT").into_iden(),
                                        Alias::new("MEMBER_ROLE_GRANT").into_iden(),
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
                                    name: Alias::new("\"AdminPermissionRequestStatus\"")
                                        .into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("APPROVED").into_iden(),
                                        Alias::new("REJECTED").into_iden(),
                                        Alias::new("EXPIRED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(ColumnDef::new(Alias::new("targetRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("targetRoleName")).string().null())
                    .col(ColumnDef::new(Alias::new("targetMemberId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("requestedPermissionBits"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("pendingRoleCreatePayload"))
                            .json()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requestedByUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("requestedByTag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("requestedVia"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("requestReason")).string().null())
                    .col(ColumnDef::new(Alias::new("staffChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffMessageId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("decidedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decidedByTag")).string().null())
                    .col(ColumnDef::new(Alias::new("decisionReason")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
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
                            .name("admin_permission_requests_guildId_fkey")
                            .from(
                                Alias::new("admin_permission_requests"),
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
                    .name("admin_permission_requests_guildId_status_idx")
                    .table(Alias::new("admin_permission_requests"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("admin_permission_requests"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
