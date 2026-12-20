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
                    .table(Alias::new("recruitment_candidatures"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discord_id")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("email")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("CandidatureStatus").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("ORAL").into_iden(),
                                        Alias::new("APPROVED").into_iden(),
                                        Alias::new("REJECTED").into_iden(),
                                        Alias::new("AUTO_REJECTED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("step_index"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("notes")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("rejection_reason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("auto_rejected"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("auto_reject_reason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("oral_result"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("OralResult").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("PASSED").into_iden(),
                                        Alias::new("FAILED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .null(),
                    )
                    .col(ColumnDef::new(Alias::new("oral_notes")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("ticket_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("assigned_tutor_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("staff_member_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reapply_after"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("processed_by_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("form_id")).string().null())
                    .col(ColumnDef::new(Alias::new("custom_form_id")).string().null())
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
                            .name("recruitment_candidatures_guild_id_guilds_fkey")
                            .from(
                                Alias::new("recruitment_candidatures"),
                                Alias::new("guild_id"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("recruitment_candidatures_form_id_recruitment_forms_fkey")
                            .from(
                                Alias::new("recruitment_candidatures"),
                                Alias::new("form_id"),
                            )
                            .to(Alias::new("recruitment_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("recruitment_candidatures_custom_form_id_custom_forms_fkey")
                            .from(
                                Alias::new("recruitment_candidatures"),
                                Alias::new("custom_form_id"),
                            )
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
                    .name("idx_recruitment_candidatures_guild_id_status")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_recruitment_candidatures_guild_id_discord_id")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("discord_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_recruitment_candidatures_form_id_created_at")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("form_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_recruitment_candidatures_custom_form_id")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("custom_form_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("recruitment_candidatures"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
