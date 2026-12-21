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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("discordId")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("email")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"CandidatureStatus\"").into_iden(),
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
                        ColumnDef::new(Alias::new("stepIndex"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("notes")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("rejectionReason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("autoRejected"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("autoRejectReason"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("oralResult"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"OralResult\"").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("oralNotes")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("ticketChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("assignedTutorId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("staffMemberId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("reapplyAfter"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("processedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("formId")).string().null())
                    .col(ColumnDef::new(Alias::new("customFormId")).string().null())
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
                            .name("recruitment_candidatures_guildId_fkey")
                            .from(
                                Alias::new("recruitment_candidatures"),
                                Alias::new("guildId"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("recruitment_candidatures_formId_fkey")
                            .from(Alias::new("recruitment_candidatures"), Alias::new("formId"))
                            .to(Alias::new("recruitment_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("recruitment_candidatures_customFormId_fkey")
                            .from(
                                Alias::new("recruitment_candidatures"),
                                Alias::new("customFormId"),
                            )
                            .to(Alias::new("custom_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("recruitment_candidatures_guildId_status_idx")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("recruitment_candidatures_guildId_discordId_idx")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("discordId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("recruitment_candidatures_formId_createdAt_idx")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("formId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_recruitment_candidatures_customFormId")
                    .table(Alias::new("recruitment_candidatures"))
                    .col(Alias::new("customFormId"))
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
