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
                    .table(Alias::new("workflow_executions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("workflowId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("RUNNING"))
                    .col(ColumnDef::new(Alias::new("triggerPayload")).json().null())
                    .col(ColumnDef::new(Alias::new("context")).json().null())
                    .col(ColumnDef::new(Alias::new("currentNodeId")).string().null())
                    .col(ColumnDef::new(Alias::new("loopStack")).json().null())
                    .col(ColumnDef::new(Alias::new("resumeAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("nodeVisits")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("iterations")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("error")).string().null())
                    .col(ColumnDef::new(Alias::new("startedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("completedAt")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_executions_workflowId_fkey")
                    .from(Alias::new("workflow_executions"), Alias::new("workflowId"))
                    .to(Alias::new("workflows"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_executions_guildId_fkey")
                    .from(Alias::new("workflow_executions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_executions_workflowId_startedAt_idx")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("workflowId"))
                    .col(Alias::new("startedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_executions_guildId_startedAt_idx")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("startedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("workflow_executions_status_resumeAt_idx")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("resumeAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_executions"))
                    .name("workflow_executions_workflowId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_executions"))
                    .name("workflow_executions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_executions_workflowId_startedAt_idx").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_executions_guildId_startedAt_idx").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("workflow_executions_status_resumeAt_idx").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_executions"))
                .to_owned())
            .await?;
        Ok(())
}
}
