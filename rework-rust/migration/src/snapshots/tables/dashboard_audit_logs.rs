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
                    .table(Alias::new("dashboard_audit_logs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("user")).string().not_null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("context")).string().not_null())
                    .col(ColumnDef::new(Alias::new("module")).string().not_null())
                    .col(ColumnDef::new(Alias::new("eventType")).string().not_null())
                    .col(ColumnDef::new(Alias::new("details")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateIso")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dashboard_audit_logs_guildId_fkey")
                    .from(Alias::new("dashboard_audit_logs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_audit_logs_guildId_dateIso_idx")
                    .table(Alias::new("dashboard_audit_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("dateIso"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("dashboard_audit_logs_guildId_eventType_dateIso_idx")
                    .table(Alias::new("dashboard_audit_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("eventType"))
                    .col(Alias::new("dateIso"))
                    .to_owned(),
            )
            .await?;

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
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("dashboard_audit_logs"))
                    .name("dashboard_audit_logs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("dashboard_audit_logs_guildId_dateIso_idx").table(Alias::new("dashboard_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("dashboard_audit_logs_guildId_eventType_dateIso_idx").table(Alias::new("dashboard_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("dashboard_audit_logs_guildId_dateIso_hors_discord_idx").table(Alias::new("dashboard_audit_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dashboard_audit_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
