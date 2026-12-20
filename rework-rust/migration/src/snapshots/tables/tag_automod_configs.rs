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
                    .table(Alias::new("tag_automod_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("test_mode")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("on_join")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("on_tag_change")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("exempt_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("exempt_user_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("allowlist_only")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("allowlist_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("allowlist_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("shared_list_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("shared_list_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("shared_list_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("preset_categories")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("preset_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("preset_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("preset_excluded")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("wave_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("wave_mode")).string().not_null().default("ADAPTIVE"))
                    .col(ColumnDef::new(Alias::new("wave_preset")).string().not_null().default("NORMAL"))
                    .col(ColumnDef::new(Alias::new("wave_threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("wave_window_sec")).integer().not_null().default(120))
                    .col(ColumnDef::new(Alias::new("wave_action")).string().not_null().default("JAIL"))
                    .col(ColumnDef::new(Alias::new("wave_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("wave_block_hours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("wave_report_fleet")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("new_account_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("new_account_days")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("new_account_scope")).string().not_null().default("UNKNOWN"))
                    .col(ColumnDef::new(Alias::new("new_account_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("new_account_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("mass_adopt_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("mass_adopt_threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("mass_adopt_window_min")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("mass_adopt_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("impersonation_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("impersonation_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("impersonation_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop()
                .table(Alias::new("tag_automod_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
