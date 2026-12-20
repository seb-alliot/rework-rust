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
                    .table(Alias::new("aegis_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("training_consent")).boolean().null())
                    .col(ColumnDef::new(Alias::new("training_consent_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("training_consent_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("training_sync")).json().null())
                    .col(ColumnDef::new(Alias::new("review_threshold")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("auto_threshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("auto_action")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("warn_weight")).integer().not_null().default(2))
                    .col(ColumnDef::new(Alias::new("timeout_minutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("notify_member")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("review_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("exempt_channel_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("exempt_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("analyze_messages")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyze_threads")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyze_voice_chats")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyze_exempt")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyze_edits")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("analyze_nicknames")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("analyze_tickets")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("ticket_priority_boost")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("conflict_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("conflict_window_sec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("conflict_message_threshold")).integer().not_null().default(4))
                    .col(ColumnDef::new(Alias::new("conflict_slowmode_sec")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("conflict_duration_min")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("harassment_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("harassment_window_min")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("harassment_threshold")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("harassment_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("harassment_long_days")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("harassment_long_threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("distress_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("distress_threshold")).integer().not_null().default(95))
                    .col(ColumnDef::new(Alias::new("distress_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("distress_cooldown_hours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("aegis_configs_guild_id_guilds_fkey")
                    .from(Alias::new("aegis_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("aegis_configs"))
                    .name("aegis_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("aegis_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
