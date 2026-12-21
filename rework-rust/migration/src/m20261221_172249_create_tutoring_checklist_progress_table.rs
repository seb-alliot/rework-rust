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
                    .table(Alias::new("tutoring_checklist_progress"))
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
                    .col(ColumnDef::new(Alias::new("itemId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("state"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"TutoringItemState\"").into_iden(),
                                    variants: vec![
                                        Alias::new("UNCHECKED").into_iden(),
                                        Alias::new("KNOWN").into_iden(),
                                        Alias::new("ACQUIRED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("UNCHECKED"),
                    )
                    .col(ColumnDef::new(Alias::new("completedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("completedByUserId"))
                            .string()
                            .null(),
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
                            .name("tutoring_checklist_progress_testingPeriodId_fkey")
                            .from(
                                Alias::new("tutoring_checklist_progress"),
                                Alias::new("testingPeriodId"),
                            )
                            .to(Alias::new("testing_periods"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("tutoring_checklist_progress_itemId_fkey")
                            .from(
                                Alias::new("tutoring_checklist_progress"),
                                Alias::new("itemId"),
                            )
                            .to(Alias::new("tutoring_items"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tutoring_checklist_progress_testingPeriodId_itemId_key")
                    .table(Alias::new("tutoring_checklist_progress"))
                    .col(Alias::new("testingPeriodId"))
                    .col(Alias::new("itemId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_checklist_progress_itemId")
                    .table(Alias::new("tutoring_checklist_progress"))
                    .col(Alias::new("itemId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("tutoring_checklist_progress"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
