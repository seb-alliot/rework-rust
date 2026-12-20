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
                    .col(ColumnDef::new(Alias::new("workflow_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("RUNNING"))
                    .col(ColumnDef::new(Alias::new("trigger_payload")).json().null())
                    .col(ColumnDef::new(Alias::new("context")).json().null())
                    .col(ColumnDef::new(Alias::new("current_node_id")).string().null())
                    .col(ColumnDef::new(Alias::new("loop_stack")).json().null())
                    .col(ColumnDef::new(Alias::new("resume_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("node_visits")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("iterations")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("error")).string().null())
                    .col(ColumnDef::new(Alias::new("started_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("completed_at")).timestamp_with_time_zone().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_executions_workflow_id_workflows_fkey")
                    .from(Alias::new("workflow_executions"), Alias::new("workflow_id"))
                    .to(Alias::new("workflows"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("workflow_executions_guild_id_guilds_fkey")
                    .from(Alias::new("workflow_executions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workflow_executions_workflow_id_started_at")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("workflow_id"))
                    .col(Alias::new("started_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workflow_executions_guild_id_started_at")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("started_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workflow_executions_status_resume_at")
                    .table(Alias::new("workflow_executions"))
                    .col(Alias::new("status"))
                    .col(Alias::new("resume_at"))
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
                    .name("workflow_executions_workflow_id_workflows_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("workflow_executions"))
                    .name("workflow_executions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_workflow_executions_workflow_id_started_at").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_workflow_executions_guild_id_started_at").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_workflow_executions_status_resume_at").table(Alias::new("workflow_executions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("workflow_executions"))
                .to_owned())
            .await?;
        Ok(())
}
}
