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
                    .table(Alias::new("wellbeing_case_notes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("caseId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("content")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("originalContent")).string().null())
                    .col(ColumnDef::new(Alias::new("editedAt")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wellbeing_case_notes_caseId_fkey")
                    .from(Alias::new("wellbeing_case_notes"), Alias::new("caseId"))
                    .to(Alias::new("wellbeing_cases"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_case_notes_caseId_createdAt_idx")
                    .table(Alias::new("wellbeing_case_notes"))
                    .col(Alias::new("caseId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("wellbeing_case_notes"))
                    .name("wellbeing_case_notes_caseId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_case_notes_caseId_createdAt_idx").table(Alias::new("wellbeing_case_notes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wellbeing_case_notes"))
                .to_owned())
            .await?;
        Ok(())
}
}
