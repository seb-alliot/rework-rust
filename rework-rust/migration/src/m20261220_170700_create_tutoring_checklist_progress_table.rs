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
                    .col(ColumnDef::new(Alias::new("period_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("state"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("TutoringItemState").into_iden(),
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
                    .col(
                        ColumnDef::new(Alias::new("completed_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("completed_by_user_id"))
                            .string()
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
                            .name("tutoring_checklist_progress_period_id_testing_periods_fkey")
                            .from(
                                Alias::new("tutoring_checklist_progress"),
                                Alias::new("period_id"),
                            )
                            .to(Alias::new("testing_periods"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("tutoring_checklist_progress_item_id_tutoring_items_fkey")
                            .from(
                                Alias::new("tutoring_checklist_progress"),
                                Alias::new("item_id"),
                            )
                            .to(Alias::new("tutoring_items"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tutoring_checklist_progress_period_id_item_id_uniq")
                    .table(Alias::new("tutoring_checklist_progress"))
                    .col(Alias::new("period_id"))
                    .col(Alias::new("item_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tutoring_checklist_progress_item_id")
                    .table(Alias::new("tutoring_checklist_progress"))
                    .col(Alias::new("item_id"))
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
