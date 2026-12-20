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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("user")).string().not_null())
                    .col(ColumnDef::new(Alias::new("action")).string().not_null())
                    .col(ColumnDef::new(Alias::new("context")).string().not_null())
                    .col(ColumnDef::new(Alias::new("module")).string().not_null())
                    .col(ColumnDef::new(Alias::new("event_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("details")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_iso")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dashboard_audit_logs_guild_id_guilds_fkey")
                    .from(Alias::new("dashboard_audit_logs"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dashboard_audit_logs_guild_id_date_iso")
                    .table(Alias::new("dashboard_audit_logs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_iso"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_dashboard_audit_logs_guild_id_event_type_date_iso")
                    .table(Alias::new("dashboard_audit_logs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("event_type"))
                    .col(Alias::new("date_iso"))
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
                    .name("dashboard_audit_logs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dashboard_audit_logs_guild_id_date_iso").table(Alias::new("dashboard_audit_logs")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_dashboard_audit_logs_guild_id_event_type_date_iso").table(Alias::new("dashboard_audit_logs")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dashboard_audit_logs"))
                .to_owned())
            .await?;
        Ok(())
}
}
