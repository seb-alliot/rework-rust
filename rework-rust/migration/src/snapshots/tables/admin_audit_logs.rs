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
                    .col(ColumnDef::new(Alias::new("actor_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actor_name")).string().null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_type")).string().null())
                    .col(ColumnDef::new(Alias::new("target_id")).string().null())
                    .col(ColumnDef::new(Alias::new("summary")).string().not_null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(ColumnDef::new(Alias::new("ip")).string().null())
                    .col(ColumnDef::new(Alias::new("outcome")).string().not_null().default("OK"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_admin_audit_logs_actor_id")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("actor_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_admin_audit_logs_action")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("action"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_admin_audit_logs_created_at")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_admin_audit_logs_target_type_target_id")
                    .table(Alias::new("admin_audit_logs"))
                    .col(Alias::new("target_type"))
                    .col(Alias::new("target_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_admin_audit_logs_actor_id").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_admin_audit_logs_action").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_admin_audit_logs_created_at").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_admin_audit_logs_target_type_target_id").table(Alias::new("admin_audit_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("admin_audit_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
