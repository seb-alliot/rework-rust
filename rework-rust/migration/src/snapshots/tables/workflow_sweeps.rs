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
                    .table(Alias::new("workflow_sweeps"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("workflowId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("sweptUntil")).date_time().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_sweeps_workflowId_fkey")
                    .from(Alias::new("workflow_sweeps"), Alias::new("workflowId"))
                    .to(Alias::new("workflows"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_sweeps"))
                    .name("workflow_sweeps_workflowId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_sweeps"))
                .to_owned())
            .await?;
        Ok(())
}
}
