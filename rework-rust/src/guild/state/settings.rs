//! The settings of a server, and those of its dashboard.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base::common::{
    database::db::{now, read_column},
    writing::format::strings_in,
};
use entities_progression::level_config;
use entities_protection::auto_mod_config;
use entities_servers::guild;
use entities_settings::dashboard_settings;
use entities_team::staff_server_link;
use guild_core::modules::states::States;

/// Where the bot writes, and the roles it knows.
pub fn channels_of(guild: &guild::Model) -> Value {
    let mut channels = json!({
        "configChannelId": or_empty(&guild.config_channel_id),
        "logChannelId": or_empty(&guild.log_channel_id),
        "logIgnoredChannelIds": guild.log_ignored_channel_ids.as_deref().unwrap_or_default(),
        "regulationChannelId": or_empty(&guild.regulation_channel_id),
        "regulationMessageId": guild.regulation_message_id,
        "regulationRoleId": guild.regulation_role_id,
        "meetingAnnouncementChannelId": or_empty(&guild.meeting_announcement_channel_id),
        "meetingVoiceChannelId": or_empty(&guild.meeting_voice_channel_id),
        "publicChannelId": or_empty(&guild.public_channel_id),
        "newsChannelId": or_empty(&guild.news_channel_id),
        "digestChannelId": or_empty(&guild.digest_channel_id),
        "baseStaffRoleId": or_empty(&guild.base_staff_role_id),
        "testStaffRoleId": or_empty(&guild.test_staff_role_id),
        "moderatorRoleId": or_empty(&guild.moderator_role_id),
        "sanctionAlertChannelId": or_empty(&guild.sanction_alert_channel_id),
        "recruitmentCategoryId": or_empty(&guild.recruitment_category_id),
        "recruitmentLogChannelId": or_empty(&guild.recruitment_log_channel_id),
    });
    for (key, channel) in [
        ("funCountingChannelId", &guild.fun_counting_channel_id),
        (
            "funOneWordStoryChannelId",
            &guild.fun_one_word_story_channel_id,
        ),
        (
            "funGuessNumberChannelId",
            &guild.fun_guess_number_channel_id,
        ),
        ("funWordChainChannelId", &guild.fun_word_chain_channel_id),
        (
            "funEmojiRiddleChannelId",
            &guild.fun_emoji_riddle_channel_id,
        ),
        ("funNeverSayChannelId", &guild.fun_never_say_channel_id),
        ("funEmojiOnlyChannelId", &guild.fun_emoji_only_channel_id),
        ("funImageOfDayChannelId", &guild.fun_image_of_day_channel_id),
        ("funConfessionChannelId", &guild.fun_confession_channel_id),
        (
            "funConfessionLogChannelId",
            &guild.fun_confession_log_channel_id,
        ),
    ] {
        channels[key] = or_empty(channel).into();
    }
    channels
}

pub fn switches(guild: &guild::Model, running: &States) -> Value {
    let runs = |key: &str| running.get(key) != Some(&false);
    json!({
        "regulationVerificationEnabled": guild.regulation_verification_enabled,
        "regulationLockEnabled": guild.regulation_lock_enabled,
        "propagateSanctions": guild.propagate_sanctions,
        "crossServerSanctionsEnabled": guild.cross_server_sanctions_enabled,
        "sanctionReportEnabled": guild.sanction_report_enabled,
        "sanctionReportSkipBots": guild.sanction_report_skip_bots,
        "translationEnabled": guild.translation_enabled,
        "codePoliceEnabled": guild.code_police_enabled,
        "analyticsEnabled": guild.analytics_enabled,
        "githubReleasesEnabled": guild.github_releases_enabled,
        "digestEnabled": guild.digest_enabled,
        "autoThreadEnabled": guild.auto_thread_enabled,
        "autoThreadChannels": guild.auto_thread_channels.as_deref().unwrap_or_default(),
        "autoThreadBotsEnabled": guild.auto_thread_bots_enabled,
        "funEnabled": guild.fun_enabled,
        "funPunitiveMode": guild.fun_punitive_mode,
        "economyEnabled": guild.economy_enabled,
        "youtubeEnabled": runs("youtube"),
        "twitchEnabled": runs("twitch"),
        "socialNetworksEnabled": runs("social_networks"),
        // The bot only keeps it in memory, on at each start.
        "recruitmentAutoRejectEnabled": true,
    })
}

fn or_empty(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or_default()
}

/// The settings that have a table of their own.
pub async fn own_settings(db: &ADb, guild_id: &str) -> Result<Map<String, Value>, DbErr> {
    let (leveling, admin_lock, staff_link) = tokio::try_join!(
        read_column::<level_config::Entity, bool>(
            db,
            level_config::Column::Enabled,
            (level_config::Column::GuildId, guild_id),
        ),
        read_column::<auto_mod_config::Entity, bool>(
            db,
            auto_mod_config::Column::AdminLockEnabled,
            (auto_mod_config::Column::GuildId, guild_id),
        ),
        staff_server_link::Entity::find()
            .select_only()
            .column(staff_server_link::Column::Id)
            .filter(staff_server_link::Column::StaffGuildId.eq(guild_id))
            .filter(staff_server_link::Column::Enabled.eq(true))
            .into_tuple::<String>()
            .one(db),
    )?;
    Ok(Map::from_iter([
        (
            "levelingEnabled".to_string(),
            leveling.unwrap_or(false).into(),
        ),
        (
            "adminLockEnabled".to_string(),
            admin_lock.unwrap_or(false).into(),
        ),
        ("isStaffServer".to_string(), staff_link.is_some().into()),
    ]))
}

/// The dashboard's own settings, created on the first visit.
pub async fn runtime(db: &ADb, guild_id: &str) -> Result<dashboard_settings::Model, DbErr> {
    let find = || search!(dashboard_settings::Entity => GuildId eq guild_id).first(db);
    if let Some(settings) = find().await? {
        return Ok(settings);
    }
    dashboard_settings::Entity::insert_many([dashboard_settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        severity_by_module: Set(Some(default_severities())),
        command_restrictions: Set(Some(json!([]))),
        updated_at: Set(now()),
        ..Default::default()
    }])
    .on_conflict_do_nothing_on([dashboard_settings::Column::GuildId])
    .exec_without_returning(db)
    .await?;
    find()
        .await?
        .ok_or_else(|| DbErr::RecordNotFound("dashboard_settings".to_string()))
}

/// What the dashboard keeps for itself.
pub fn preferences(guild: &guild::Model, runtime: &dashboard_settings::Model) -> Value {
    json!({
        "commandRestrictions": command_restrictions(runtime.command_restrictions.as_ref()),
        "sidebarFavorites": runtime.sidebar_favorites.iter()
            .flatten()
            .filter(|path| path.starts_with('/'))
            .collect::<Vec<_>>(),
        "messageTemplate": runtime.message_template,
        "notifications": {
            "discordChannel": guild.status_check_channel_id.as_ref()
                .map_or_else(|| "#alertes-redaction".to_string(), |id| format!("<#{id}>")),
            "email": runtime.email,
            "emailEnabled": runtime.email_enabled,
            "cloudBackup": runtime.cloud_backup,
            "debugLog": runtime.debug_log,
            "killSwitchEnabled": runtime.kill_switch_enabled,
            "severityByModule": severities(runtime.severity_by_module.as_ref()),
        },
    })
}

fn default_severities() -> Value {
    json!([{ "module": "Auto-Modération", "level": "attention" }])
}

/// How much each module may alert, without the entries that make no sense.
fn severities(saved: Option<&Value>) -> Value {
    let known: Vec<Value> = saved
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let module = entry.get("module")?.as_str()?;
            let level = entry.get("level")?.as_str()?;
            matches!(level, "off" | "info" | "attention" | "critique")
                .then(|| json!({ "module": module, "level": level }))
        })
        .collect();
    if known.is_empty() {
        default_severities()
    } else {
        known.into()
    }
}

/// Who may use each command, and where.
fn command_restrictions(saved: Option<&Value>) -> Vec<Value> {
    saved
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let name = entry.get("commandName")?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let ids = |key: &str| -> Vec<String> {
                let mut known = HashSet::new();
                entry
                    .get(key)
                    .into_iter()
                    .flat_map(strings_in)
                    .map(|id| id.chars().filter(char::is_ascii_digit).collect::<String>())
                    .filter(|id| !id.is_empty() && known.insert(id.clone()))
                    .collect()
            };
            Some(json!({
                "commandName": name,
                "enabled": entry.get("enabled") != Some(&Value::Bool(false)),
                "allowedChannelIds": ids("allowedChannelIds"),
                "blockedChannelIds": ids("blockedChannelIds"),
                "allowedRoleIds": ids("allowedRoleIds"),
                "blockedRoleIds": ids("blockedRoleIds"),
                "allowedUserIds": ids("allowedUserIds"),
                "blockedUserIds": ids("blockedUserIds"),
            }))
        })
        .collect()
}
