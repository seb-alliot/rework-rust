//! The filters a server starts with: the « standard » preset of the page, the one it
//! recommends.
use runique::prelude::*;

use base_bot::told::after_write::{NATIVE_AUTOMOD, tell_bot};
use base_database::db::create_or_change;
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use entities_protection::{auto_mod_config as filters, raid_protection_config as raid};
use guild_raid_protection::settings;

use super::filter_changes::why_not_on_discord;

/// Turns them on for a server where no filter is: one already on was set by hand. Gives
/// what to tell when Discord's own AutoMod can't have them.
pub async fn arm(engine: &AEngine, guild_id: &str) -> Result<Option<String>, DbErr> {
    let db = &engine.db;
    if !has_filter_on(db, guild_id).await? {
        create_or_change(db, filters_of(guild_id), &[filters::Column::GuildId]).await?;
        create_or_change(db, raid_of(guild_id), &[raid::Column::GuildId]).await?;
    }
    tell_changed(engine, guild_id).await;
    Ok(why_not_on_discord(guild_id).await)
}

/// Turns on what stops the spam, the other filters staying as they are.
pub async fn arm_against_spam(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let filters = filters::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        spam_enabled: Set(true),
        spam_group_slowmode_enabled: Set(true),
        preventive_slowmode_enabled: Set(true),
        ..Default::default()
    };
    create_or_change(&engine.db, filters, &[filters::Column::GuildId]).await?;
    tell_changed(engine, guild_id).await;
    Ok(())
}

async fn tell_changed(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    tell_bot(guild_id, NATIVE_AUTOMOD);
    native_rules::copy_filters(engine, guild_id);
}

async fn has_filter_on(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let (filters, raid) = tokio::try_join!(
        super::filters::of_server(db, guild_id),
        settings::of_server(db, guild_id)
    )?;
    Ok(filters.spam_enabled
        || filters.links_enabled
        || filters.caps_enabled
        || filters.emojis_enabled
        || filters.mentions_enabled
        || filters.ghost_ping_enabled
        || filters.anti_everyone_enabled
        || filters.profanity_enabled
        || filters.invite_filter_enabled
        || raid.anti_raid_enabled
        || raid.scam_filter_enabled
        || raid.scam_image_filter_enabled)
}

fn filters_of(guild_id: &str) -> filters::ActiveModel {
    filters::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        spam_enabled: Set(true),
        spam_limit: Set(5),
        spam_interval_seconds: Set(5),
        spam_action: Set("TIMEOUT".to_string()),
        links_enabled: Set(true),
        links_action: Set("DELETE_AND_WARN".to_string()),
        caps_enabled: Set(true),
        caps_threshold_percent: Set(80),
        caps_min_length: Set(10),
        emojis_enabled: Set(true),
        emojis_limit: Set(10),
        mentions_enabled: Set(true),
        mentions_limit: Set(5),
        ghost_ping_enabled: Set(true),
        ghost_ping_action: Set("ALERT".to_string()),
        anti_everyone_enabled: Set(true),
        anti_everyone_action: Set("DELETE_AND_WARN".to_string()),
        profanity_enabled: Set(true),
        profanity_action: Set("BLOCK".to_string()),
        profanity_timeout_sec: Set(60),
        invite_filter_enabled: Set(true),
        invite_filter_action: Set("BLOCK".to_string()),
        invite_filter_timeout_sec: Set(60),
        ..Default::default()
    }
}

fn raid_of(guild_id: &str) -> raid::ActiveModel {
    raid::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        anti_raid_enabled: Set(true),
        anti_raid_join_threshold: Set(10),
        anti_raid_join_window_sec: Set(60),
        anti_raid_action: Set("LOCK".to_string()),
        anti_raid_auto_disable_minutes: Set(30),
        scam_filter_enabled: Set(true),
        scam_filter_action: Set("DELETE_AND_TIMEOUT".to_string()),
        scam_filter_timeout_min: Set(60),
        scam_image_filter_enabled: Set(true),
        ..Default::default()
    }
}
