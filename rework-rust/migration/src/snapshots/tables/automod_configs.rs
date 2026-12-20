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
                    .table(Alias::new("automod_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("discord_auto_mod_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("spam_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("spam_limit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("spam_interval_seconds")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("spam_action")).string().not_null().default("TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("spam_group_slowmode_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("spam_group_slowmode_seconds")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("spam_group_slowmode_minutes")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_msg_threshold")).integer().not_null().default(15))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_min_users")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_window_sec")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_seconds")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("preventive_slowmode_minutes")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("links_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("links_action")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("links_whitelist")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("discord_rules_warn")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("links_level")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("hate_symbols_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("hate_symbols_action")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("hate_symbols_allowed")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("caps_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("caps_threshold_percent")).integer().not_null().default(80))
                    .col(ColumnDef::new(Alias::new("caps_min_length")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("emojis_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("emojis_limit")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("mentions_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("mentions_limit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("ghost_ping_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ghost_ping_action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("anti_everyone_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("anti_everyone_action")).string().not_null().default("DELETE_AND_WARN"))
                    .col(ColumnDef::new(Alias::new("custom_words_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("custom_words_action")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("custom_words")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("custom_words_allow_list")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("custom_words_timeout_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("profanity_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("profanity_preset_profanity")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanity_preset_sexual")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanity_preset_slurs")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("profanity_action")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("profanity_allow_list")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("profanity_timeout_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("invite_filter_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_filter_action")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("invite_filter_allowed_guilds")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("invite_filter_timeout_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("anti_bot_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("anti_bot_action")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("anti_bot_bypass_users")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("anti_bot_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("bypass_roles")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("bypass_channels")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("admin_lock_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("admin_lock_action")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("admin_lock_security_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("admin_lock_notify_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("burst_suspend_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("burst_suspend_fast_limit")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("burst_suspend_fast_window_sec")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("burst_suspend_slow_limit")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("burst_suspend_slow_window_sec")).integer().not_null().default(60))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("automod_configs_guild_id_guilds_fkey")
                    .from(Alias::new("automod_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("automod_configs"))
                    .name("automod_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("automod_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
