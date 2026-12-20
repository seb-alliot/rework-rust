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
                    .table(Alias::new("workflow_execution_steps"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("execution_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("order")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("node_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("node_type")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("OK"),
                    )
                    .col(ColumnDef::new(Alias::new("inputs")).json().null())
                    .col(ColumnDef::new(Alias::new("outputs")).json().null())
                    .col(ColumnDef::new(Alias::new("error")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("duration_ms"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("started_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("workflow_execution_steps_execution_id_workflow_executions_fkey")
                            .from(
                                Alias::new("workflow_execution_steps"),
                                Alias::new("execution_id"),
                            )
                            .to(Alias::new("workflow_executions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workflow_execution_steps_execution_id_order")
                    .table(Alias::new("workflow_execution_steps"))
                    .col(Alias::new("execution_id"))
                    .col(Alias::new("order"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("workflow_execution_steps"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
