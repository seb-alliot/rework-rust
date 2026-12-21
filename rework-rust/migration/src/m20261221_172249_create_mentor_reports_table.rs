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
                    .table(Alias::new("mentor_reports"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("testingPeriodId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"MentorReportType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("POSITIVE").into_iden(),
                                        Alias::new("NEGATIVE").into_iden(),
                                        Alias::new("NEUTRAL").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("mentor_reports_testingPeriodId_fkey")
                            .from(Alias::new("mentor_reports"), Alias::new("testingPeriodId"))
                            .to(Alias::new("testing_periods"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("mentor_reports_authorId_fkey")
                            .from(Alias::new("mentor_reports"), Alias::new("authorId"))
                            .to(Alias::new("staff_members"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("mentor_reports_testingPeriodId_idx")
                    .table(Alias::new("mentor_reports"))
                    .col(Alias::new("testingPeriodId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_mentor_reports_authorId")
                    .table(Alias::new("mentor_reports"))
                    .col(Alias::new("authorId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("mentor_reports")).to_owned())
            .await?;
        Ok(())
    }
}
