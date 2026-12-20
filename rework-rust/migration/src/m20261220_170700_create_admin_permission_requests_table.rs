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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("AdminPermissionRequestType").into_iden(),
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
                                    name: Alias::new("AdminPermissionRequestStatus").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("target_role_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("target_role_name"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("target_member_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requested_permission_bits"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("pending_role_create_payload"))
                            .json()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requested_by_user_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requested_by_tag"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requested_via"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("request_reason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("staff_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staff_message_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decided_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decided_by_tag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("decision_reason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decided_at"))
                            .timestamp_with_time_zone()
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
                            .name("admin_permission_requests_guild_id_guilds_fkey")
                            .from(
                                Alias::new("admin_permission_requests"),
                                Alias::new("guild_id"),
                            )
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
                    .name("idx_admin_permission_requests_guild_id_status")
                    .table(Alias::new("admin_permission_requests"))
                    .col(Alias::new("guild_id"))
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
