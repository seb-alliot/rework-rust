// runique: from m20261221_172249_create_dashboard_audit_logs_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("dashboard_audit_logs_guildId_dateIso_hors_discord_idx")
                    .table(Alias::new("dashboard_audit_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("dateIso"))
                    .and_where(Expr::col(Alias::new("eventType")).ne("Discord"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "dashboard_audit_logs",
            "dashboard_audit_logs_guildId_dateIso_hors_discord_idx",
        )
        .await?;
        Ok(())
    }
}
