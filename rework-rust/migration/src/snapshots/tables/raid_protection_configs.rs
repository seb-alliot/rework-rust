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
                    .table(Alias::new("raid_protection_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("captcha_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("captcha_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("captcha_unverified_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("captcha_verified_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("captcha_timeout_minutes")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("captcha_max_attempts")).integer().not_null().default(3))
                    .col(ColumnDef::new(Alias::new("captcha_fail_action")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("captcha_log_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("captcha_mode")).string().not_null().default("IMAGE"))
                    .col(ColumnDef::new(Alias::new("captcha_voice_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("captcha_voice_locale")).string().not_null().default("FR"))
                    .col(ColumnDef::new(Alias::new("captcha_voice_queue_limit")).integer().not_null().default(25))
                    .col(ColumnDef::new(Alias::new("captcha_trigger")).string().not_null().default("ALWAYS"))
                    .col(ColumnDef::new(Alias::new("captcha_use_server_icon")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("shield_level")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("shield_panel_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("shield_panel_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("shield_status_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("shield_state")).json().null())
                    .col(ColumnDef::new(Alias::new("shield_changed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("shield_changed_by")).string().null())
                    .col(ColumnDef::new(Alias::new("anti_raid_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("anti_raid_join_threshold")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("anti_raid_join_window_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("anti_raid_action")).string().not_null().default("LOCK"))
                    .col(ColumnDef::new(Alias::new("anti_raid_alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("anti_raid_auto_disable_minutes")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("raid_mode_active")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("raid_mode_activated_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("raid_mode_manual")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("account_age_guard_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("account_age_min_value")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("account_age_min_unit")).string().not_null().default("DAYS"))
                    .col(ColumnDef::new(Alias::new("account_age_action")).string().not_null().default("KICK"))
                    .col(ColumnDef::new(Alias::new("account_age_alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("account_age_message")).string().not_null().default("Ton compte Discord est trop récent pour rejoindre ce serveur."))
                    .col(ColumnDef::new(Alias::new("account_age_whitelist")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("join_lock_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("join_lock_until")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("join_lock_kick")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("join_lock_message")).string().not_null().default("Le serveur est temporairement fermé aux nouvelles arrivées. Merci de réessayer plus tard."))
                    .col(ColumnDef::new(Alias::new("dm_lock_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("dm_lock_until")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("reports_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reports_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("reports_cooldown_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("reports_anonymous")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tag_role_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("tag_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("scam_filter_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scam_filter_action")).string().not_null().default("DELETE_AND_TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("scam_filter_timeout_min")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("scam_filter_custom_domains")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("scam_filter_whitelist")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("scam_filter_alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("scam_image_filter_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scam_qr_filter_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("scam_qr_trusted_messages")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("scam_ocr_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_guard_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_emergency_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_require_unitary")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_validation_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("invite_spam_threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("invite_spam_window_sec")).integer().not_null().default(60))
                    .col(ColumnDef::new(Alias::new("invite_alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("invite_bypass_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("role_persist_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("role_persist_mode")).string().not_null().default("ALL"))
                    .col(ColumnDef::new(Alias::new("role_persist_role_ids")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("role_persist_max_days")).integer().not_null().default(90))
                    .col(ColumnDef::new(Alias::new("role_persist_staff")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("other_invites_mode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("other_friend_invites")).string().not_null().default("FOLLOW"))
                    .col(ColumnDef::new(Alias::new("other_forwards_mode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("other_tags_mode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("other_servers")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("other_sanction")).string().not_null().default("DELETE"))
                    .col(ColumnDef::new(Alias::new("other_duration_min")).integer().null().default(60))
                    .col(ColumnDef::new(Alias::new("file_filter_mode")).string().not_null().default("OFF"))
                    .col(ColumnDef::new(Alias::new("file_groups")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("file_extensions")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("file_reject_corrupted")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("file_sanction")).string().not_null().default("DELETE"))
                    .col(ColumnDef::new(Alias::new("file_duration_min")).integer().null().default(60))
                    .col(ColumnDef::new(Alias::new("jail_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("jail_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("jail_strip_roles")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("discord_quarantine_sync_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("vision_enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("vision_sanction")).string().not_null().default("TIMEOUT"))
                    .col(ColumnDef::new(Alias::new("vision_duration_min")).integer().null().default(1440))
                    .col(ColumnDef::new(Alias::new("vision_review_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("vision_notify_member")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("vision_uncertain_delete")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("raid_protection_configs_guild_id_guilds_fkey")
                    .from(Alias::new("raid_protection_configs"), Alias::new("guild_id"))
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
                    .table(Alias::new("raid_protection_configs"))
                    .name("raid_protection_configs_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("raid_protection_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
