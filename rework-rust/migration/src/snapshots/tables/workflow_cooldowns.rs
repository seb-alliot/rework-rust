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
                    .table(Alias::new("workflow_cooldowns"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("workflowId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("nodeId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("subjectKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("until")).date_time().not_null())
                    .primary_key(Index::create().col(Alias::new("workflowId")).col(Alias::new("nodeId")).col(Alias::new("subjectKey")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_cooldowns_workflowId_fkey")
                    .from(Alias::new("workflow_cooldowns"), Alias::new("workflowId"))
                    .to(Alias::new("workflows"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_cooldowns_until_idx")
                    .table(Alias::new("workflow_cooldowns"))
                    .col(Alias::new("until"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_cooldowns"))
                    .name("workflow_cooldowns_workflowId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_cooldowns_until_idx").table(Alias::new("workflow_cooldowns")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_cooldowns"))
                .to_owned())
            .await?;
        Ok(())
}
}
