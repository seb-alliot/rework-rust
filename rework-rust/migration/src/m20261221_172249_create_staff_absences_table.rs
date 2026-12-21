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
                    .table(Alias::new("staff_absences"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("staffUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("startDate"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("endDate")).date_time().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("type"))
                            .string()
                            .not_null()
                            .default("Autre"),
                    )
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isIndefinite"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyOnMention"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"AbsenceStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("ACKNOWLEDGED").into_iden(),
                                        Alias::new("APPROVED").into_iden(),
                                        Alias::new("REJECTED").into_iden(),
                                        Alias::new("CANCELED").into_iden(),
                                        Alias::new("ENDED").into_iden(),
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
                        ColumnDef::new(Alias::new("isVoid"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("superiorUserId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("superiorNotifiedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decisionByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decisionNote")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("endedByUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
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
                            .name("staff_absences_staffUserId_fkey")
                            .from(Alias::new("staff_absences"), Alias::new("staffUserId"))
                            .to(Alias::new("staff_members"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_absences_guildId_fkey")
                            .from(Alias::new("staff_absences"), Alias::new("guildId"))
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
                    .name("staff_absences_guildId_staffUserId_idx")
                    .table(Alias::new("staff_absences"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_absences_guildId_status_idx")
                    .table(Alias::new("staff_absences"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_absences_staffUserId")
                    .table(Alias::new("staff_absences"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("staff_absences")).to_owned())
            .await?;
        Ok(())
    }
}
