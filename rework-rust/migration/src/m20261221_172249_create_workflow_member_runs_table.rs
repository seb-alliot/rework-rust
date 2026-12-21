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
                    .table(Alias::new("workflow_member_runs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("workflowId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("period")).string().not_null())
                    .col(ColumnDef::new(Alias::new("periodKey")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("workflowId"))
                            .col(Alias::new("userId"))
                            .col(Alias::new("period")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("workflow_member_runs_workflowId_fkey")
                            .from(Alias::new("workflow_member_runs"), Alias::new("workflowId"))
                            .to(Alias::new("workflows"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("workflow_member_runs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
