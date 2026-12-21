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
                    .table(Alias::new("event_quiz_questions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("eventId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("text")).string().not_null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("options")).json().not_null())
                    .col(
                        ColumnDef::new(Alias::new("correctOptionIndex"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sortOrder"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"EventStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("DRAFT").into_iden(),
                                        Alias::new("PUBLISHED").into_iden(),
                                        Alias::new("ONGOING").into_iden(),
                                        Alias::new("COMPLETED").into_iden(),
                                        Alias::new("CANCELLED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("DRAFT"),
                    )
                    .col(ColumnDef::new(Alias::new("startTime")).date_time().null())
                    .col(ColumnDef::new(Alias::new("endTime")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("event_quiz_questions_eventId_fkey")
                            .from(Alias::new("event_quiz_questions"), Alias::new("eventId"))
                            .to(Alias::new("events"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_quiz_questions_eventId")
                    .table(Alias::new("event_quiz_questions"))
                    .col(Alias::new("eventId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("event_quiz_questions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
