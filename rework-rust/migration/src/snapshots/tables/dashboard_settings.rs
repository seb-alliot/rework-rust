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
                    .table(Alias::new("dashboard_settings"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("email")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("email_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("cloud_backup")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("debug_log")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("kill_switch_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("severity_by_module")).json().null())
                    .col(ColumnDef::new(Alias::new("command_restrictions")).json().null())
                    .col(ColumnDef::new(Alias::new("sidebar_favorites")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("message_template")).string().not_null().default("🔔 {titre}\n\n{resume}\n\nSource: {source}\nAuteur: {auteur}\n\nPublié automatiquement par Kotbo."))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dashboard_settings_guild_id_guilds_fkey")
                    .from(Alias::new("dashboard_settings"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("dashboard_settings"))
                    .name("dashboard_settings_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("dashboard_settings"))
                .to_owned())
            .await?;
        Ok(())
}
}
