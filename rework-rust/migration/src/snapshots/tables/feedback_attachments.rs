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
                    .table(Alias::new("feedback_attachments"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("feedbackId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fileName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sizeBytes")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("data")).blob().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("feedback_attachments_feedbackId_fkey")
                    .from(Alias::new("feedback_attachments"), Alias::new("feedbackId"))
                    .to(Alias::new("feedbacks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("feedback_attachments_feedbackId_idx")
                    .table(Alias::new("feedback_attachments"))
                    .col(Alias::new("feedbackId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("feedback_attachments"))
                    .name("feedback_attachments_feedbackId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("feedback_attachments_feedbackId_idx").table(Alias::new("feedback_attachments")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("feedback_attachments"))
                .to_owned())
            .await?;
        Ok(())
}
}
