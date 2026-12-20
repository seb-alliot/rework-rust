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
                    .table(Alias::new("spam_detection_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("shadow_mode")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("log_threshold")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("delete_threshold")).integer().not_null().default(55))
                    .col(ColumnDef::new(Alias::new("timeout_threshold")).integer().not_null().default(75))
                    .col(ColumnDef::new(Alias::new("ban_threshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("timeout_minutes")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("bypass_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("bypass_channel_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("typing_signal_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("paste_signal_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("cross_channel_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("duplicate_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("cadence_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("content_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("trust_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("window_seconds")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("cross_channel_threshold")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("duplicate_similarity")).double().not_null().default(0.85))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("spam_detection_configs_guild_id_guilds_fkey")
                    .from(Alias::new("spam_detection_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("spam_detection_configs"))
                    .name("spam_detection_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("spam_detection_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
