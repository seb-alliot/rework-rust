//! The settings of a server, and those of its dashboard.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::{now, read_column};
use entities_progression::level_config;
use entities_protection::auto_mod_config;
use entities_settings::dashboard_settings;
use entities_team::staff_server_link;
use guild_core::modules::states::States;
use guild_recruitment::auto_refusal::AutoRefusal;

use crate::{preferences::DEFAULT_SEVERITIES, server_row::ServerRow};

/// Where the bot writes, and the roles it knows; empty texts without any.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Channels<'a> {
    config_channel_id: &'a str,
    log_channel_id: &'a str,
    log_ignored_channel_ids: &'a [String],
    regulation_channel_id: &'a str,
    regulation_message_id: Option<&'a str>,
    regulation_role_id: Option<&'a str>,
    meeting_announcement_channel_id: &'a str,
    meeting_voice_channel_id: &'a str,
    public_channel_id: &'a str,
    news_channel_id: &'a str,
    digest_channel_id: &'a str,
    base_staff_role_id: &'a str,
    test_staff_role_id: &'a str,
    moderator_role_id: &'a str,
    sanction_alert_channel_id: &'a str,
    recruitment_category_id: &'a str,
    recruitment_log_channel_id: &'a str,
    fun_counting_channel_id: &'a str,
    fun_one_word_story_channel_id: &'a str,
    fun_guess_number_channel_id: &'a str,
    fun_word_chain_channel_id: &'a str,
    fun_emoji_riddle_channel_id: &'a str,
    fun_never_say_channel_id: &'a str,
    fun_emoji_only_channel_id: &'a str,
    fun_image_of_day_channel_id: &'a str,
    fun_confession_channel_id: &'a str,
    fun_confession_log_channel_id: &'a str,
}

impl<'a> Channels<'a> {
    pub fn of(guild: &'a ServerRow) -> Self {
        Self {
            config_channel_id: or_empty(&guild.config_channel_id),
            log_channel_id: or_empty(&guild.log_channel_id),
            log_ignored_channel_ids: guild.log_ignored_channel_ids.as_deref().unwrap_or_default(),
            regulation_channel_id: or_empty(&guild.regulation_channel_id),
            regulation_message_id: guild.regulation_message_id.as_deref(),
            regulation_role_id: guild.regulation_role_id.as_deref(),
            meeting_announcement_channel_id: or_empty(&guild.meeting_announcement_channel_id),
            meeting_voice_channel_id: or_empty(&guild.meeting_voice_channel_id),
            public_channel_id: or_empty(&guild.public_channel_id),
            news_channel_id: or_empty(&guild.news_channel_id),
            digest_channel_id: or_empty(&guild.digest_channel_id),
            base_staff_role_id: or_empty(&guild.base_staff_role_id),
            test_staff_role_id: or_empty(&guild.test_staff_role_id),
            moderator_role_id: or_empty(&guild.moderator_role_id),
            sanction_alert_channel_id: or_empty(&guild.sanction_alert_channel_id),
            recruitment_category_id: or_empty(&guild.recruitment_category_id),
            recruitment_log_channel_id: or_empty(&guild.recruitment_log_channel_id),
            fun_counting_channel_id: or_empty(&guild.fun_counting_channel_id),
            fun_one_word_story_channel_id: or_empty(&guild.fun_one_word_story_channel_id),
            fun_guess_number_channel_id: or_empty(&guild.fun_guess_number_channel_id),
            fun_word_chain_channel_id: or_empty(&guild.fun_word_chain_channel_id),
            fun_emoji_riddle_channel_id: or_empty(&guild.fun_emoji_riddle_channel_id),
            fun_never_say_channel_id: or_empty(&guild.fun_never_say_channel_id),
            fun_emoji_only_channel_id: or_empty(&guild.fun_emoji_only_channel_id),
            fun_image_of_day_channel_id: or_empty(&guild.fun_image_of_day_channel_id),
            fun_confession_channel_id: or_empty(&guild.fun_confession_channel_id),
            fun_confession_log_channel_id: or_empty(&guild.fun_confession_log_channel_id),
        }
    }
}

/// What is on or off.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switches<'a> {
    regulation_verification_enabled: bool,
    regulation_lock_enabled: bool,
    propagate_sanctions: bool,
    cross_server_sanctions_enabled: bool,
    sanction_report_enabled: bool,
    sanction_report_skip_bots: bool,
    translation_enabled: bool,
    code_police_enabled: bool,
    analytics_enabled: bool,
    github_releases_enabled: bool,
    digest_enabled: bool,
    auto_thread_enabled: bool,
    auto_thread_channels: &'a [String],
    auto_thread_bots_enabled: bool,
    fun_enabled: bool,
    fun_punitive_mode: bool,
    economy_enabled: bool,
    youtube_enabled: bool,
    twitch_enabled: bool,
    social_networks_enabled: bool,
    recruitment_auto_reject: AutoRefusal,
}

impl<'a> Switches<'a> {
    pub fn of(guild: &'a ServerRow, running: &States) -> Self {
        let runs = |key: &str| running.get(key) != Some(&false);
        Self {
            regulation_verification_enabled: guild.regulation_verification_enabled,
            regulation_lock_enabled: guild.regulation_lock_enabled,
            propagate_sanctions: guild.propagate_sanctions,
            cross_server_sanctions_enabled: guild.cross_server_sanctions_enabled,
            sanction_report_enabled: guild.modules.sanction_report_enabled,
            sanction_report_skip_bots: guild.sanction_report_skip_bots,
            translation_enabled: guild.modules.translation_enabled,
            code_police_enabled: guild.modules.code_police_enabled,
            analytics_enabled: guild.modules.analytics_enabled,
            github_releases_enabled: guild.github_releases_enabled,
            digest_enabled: guild.modules.digest_enabled,
            auto_thread_enabled: guild.modules.auto_thread_enabled,
            auto_thread_channels: guild.auto_thread_channels.as_deref().unwrap_or_default(),
            auto_thread_bots_enabled: guild.auto_thread_bots_enabled,
            fun_enabled: guild.modules.fun_enabled,
            fun_punitive_mode: guild.fun_punitive_mode,
            economy_enabled: guild.modules.economy_enabled,
            youtube_enabled: runs("youtube"),
            twitch_enabled: runs("twitch"),
            social_networks_enabled: runs("social_networks"),
            recruitment_auto_reject: AutoRefusal::read(
                guild
                    .recruitment_auto_reject
                    .as_ref()
                    .unwrap_or(&Value::Null),
            ),
        }
    }
}

fn or_empty(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or_default()
}

/// The settings that have a table of their own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnSettings {
    leveling_enabled: bool,
    admin_lock_enabled: bool,
    is_staff_server: bool,
}

pub async fn own_settings(db: &ADb, guild_id: &str) -> Result<OwnSettings, DbErr> {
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
    Ok(OwnSettings {
        leveling_enabled: leveling.unwrap_or(false),
        admin_lock_enabled: admin_lock.unwrap_or(false),
        is_staff_server: staff_link.is_some(),
    })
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

fn default_severities() -> Value {
    json!(DEFAULT_SEVERITIES)
}
