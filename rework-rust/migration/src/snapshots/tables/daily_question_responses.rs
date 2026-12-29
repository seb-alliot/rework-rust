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
                    .table(Alias::new("daily_question_responses"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("questionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("answer")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("daily_question_responses_questionId_fkey")
                    .from(Alias::new("daily_question_responses"), Alias::new("questionId"))
                    .to(Alias::new("daily_questions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("daily_question_responses_questionId_userId_key")
                    .table(Alias::new("daily_question_responses"))
                    .col(Alias::new("questionId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("daily_question_responses_userId_idx")
                    .table(Alias::new("daily_question_responses"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("daily_question_responses"))
                    .name("daily_question_responses_questionId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("daily_question_responses_questionId_userId_key").table(Alias::new("daily_question_responses")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("daily_question_responses_userId_idx").table(Alias::new("daily_question_responses")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("daily_question_responses"))
                .to_owned())
            .await?;
        Ok(())
}
}
