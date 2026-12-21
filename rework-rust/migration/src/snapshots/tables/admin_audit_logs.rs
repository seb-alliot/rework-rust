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
                    .table(Alias::new("admin_audit_logs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("actorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actorName")).string().null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("targetType")).string().null())
                    .col(ColumnDef::new(Alias::new("targetId")).string().null())
                    .col(ColumnDef::new(Alias::new("summary")).string().not_null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("ip")).string().null())
                    .col(ColumnDef::new(Alias::new("outcome")).string().not_null().default("OK"))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("admin_audit_logs_actorId_idx")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("actorId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("admin_audit_logs_action_idx")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("action"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("admin_audit_logs_createdAt_idx")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("admin_audit_logs_targetType_targetId_idx")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("targetType"))
                    .col(Alias::new("targetId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("admin_audit_logs_actorId_idx").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("admin_audit_logs_action_idx").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("admin_audit_logs_createdAt_idx").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("admin_audit_logs_targetType_targetId_idx").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("admin_audit_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
