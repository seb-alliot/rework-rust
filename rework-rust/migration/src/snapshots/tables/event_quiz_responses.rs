// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("event_quiz_responses"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("questionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("participantId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("optionIndex")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("isCorrect")).boolean().not_null())
                    .col(ColumnDef::new(Alias::new("responseTimeMs")).integer().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_quiz_responses_questionId_fkey")
                    .from(Alias::new("event_quiz_responses"), Alias::new("questionId"))
                    .to(Alias::new("event_quiz_questions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("event_quiz_responses_participantId_fkey")
                    .from(Alias::new("event_quiz_responses"), Alias::new("participantId"))
                    .to(Alias::new("event_participants"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("event_quiz_responses_questionId_participantId_key")
                    .table(Alias::new("event_quiz_responses"))
                    .col(Alias::new("questionId"))
                    .col(Alias::new("participantId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_event_quiz_responses_participantId")
                    .table(Alias::new("event_quiz_responses"))
                    .col(Alias::new("participantId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_quiz_responses"))
                    .name("event_quiz_responses_questionId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("event_quiz_responses"))
                    .name("event_quiz_responses_participantId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("event_quiz_responses_questionId_participantId_key").table(Alias::new("event_quiz_responses")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_event_quiz_responses_participantId").table(Alias::new("event_quiz_responses")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("event_quiz_responses"))
                .to_owned())
            .await?;
        Ok(())
}
}
