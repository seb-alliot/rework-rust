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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("email")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("emailEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("cloudBackup")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("debugLog")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("killSwitchEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("severityByModule")).json().null())
                    .col(ColumnDef::new(Alias::new("commandRestrictions")).json().null())
                    .col(ColumnDef::new(Alias::new("sidebarFavorites")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("messageTemplate")).string().not_null().default("🔔 {titre}\n\n{resume}\n\nSource: {source}\nAuteur: {auteur}\n\nPublié automatiquement par Kotbo."))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("dashboard_settings_guildId_fkey")
                    .from(Alias::new("dashboard_settings"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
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
                    .name("dashboard_settings_guildId_fkey")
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
