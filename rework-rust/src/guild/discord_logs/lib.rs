//! `/api/dashboard/guilds/{guild_id}/logs/event-configs`: which events the
//! server's journals publish, and in which channel.
//!
//! Changing them stays with the bot: it checks each channel on Discord.
pub mod formulaires;
pub mod journal;
pub mod publication_settings;
mod routes;
pub mod structural_changes;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

pub use crate::formulaires::EVENT_TYPES;
use crate::formulaires::is_usually_published;
use base_database::db::{now, read_column};
use base_web::response::Failure;
use entities_protection::{
    aegis_config, auto_mod_config, raid_protection_config, spam_detection_config,
    tag_automod_config,
};
use entities_servers::{guild, guild_log_event_config as event_setting};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

/// The module, and its section.
const LOGS: &str = "logs";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigsAnswer {
    pub configs: Vec<ListedSetting>,
    pub module_channels: ShownModuleChannel,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSetting {
    pub event_type: String,
    pub enabled: bool,
    pub channel_id: Option<String>,
}

/// `GET /logs/event-configs`: one line per event, and the channels the
/// modules already chose for theirs.
///
/// The missing lines are written as the bot takes them: it changes nothing to
/// what it does, it only lets the page show and set them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, LOGS).await?.rights(LOGS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(LOGS));
    }
    let guild_id = member.guild_id.as_str();

    let known: Vec<String> = event_setting::Entity::find()
        .select_only()
        .column(event_setting::Column::EventType)
        .filter(event_setting::Column::GuildId.eq(guild_id))
        .into_tuple()
        .all(db)
        .await?;
    let missing: Vec<event_setting::ActiveModel> = EVENT_TYPES
        .iter()
        .filter(|kind| !known.iter().any(|known| known == *kind))
        .map(|kind| event_setting::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_owned()),
            event_type: Set((*kind).to_owned()),
            enabled: Set(is_usually_published(kind)),
            channel_id: Set(None),
            created_at: Set(now()),
            updated_at: Set(now()),
        })
        .collect();
    if !missing.is_empty() {
        event_setting::Entity::insert_many(missing)
            .on_conflict_do_nothing()
            .exec_without_returning(db)
            .await?;
    }

    let (settings, module_channels) = tokio::try_join!(
        event_setting::Entity::find()
            .select_only()
            .columns([
                event_setting::Column::EventType,
                event_setting::Column::Enabled,
                event_setting::Column::ChannelId,
            ])
            .filter(event_setting::Column::GuildId.eq(guild_id))
            .filter(event_setting::Column::EventType.is_in(EVENT_TYPES))
            .order_by_asc(event_setting::Column::EventType)
            .into_tuple::<(String, bool, Option<String>)>()
            .all(db),
        module_channels(db, guild_id),
    )?;
    let settings: Vec<_> = settings
        .into_iter()
        .map(|(kind, enabled, channel_id)| ListedSetting {
            event_type: kind,
            enabled,
            channel_id,
        })
        .collect();
    Ok(Json(ConfigsAnswer {
        configs: settings,
        module_channels,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownModuleChannel {
    #[serde(rename = "automod_spam")]
    pub automod_spam: Option<String>,
    #[serde(rename = "vision_blocked")]
    pub vision_blocked: Option<String>,
    #[serde(rename = "security_captcha")]
    pub security_captcha: Option<String>,
    #[serde(rename = "automod_tag")]
    pub automod_tag: Option<String>,
    #[serde(rename = "aegis_alert")]
    pub aegis_alert: Option<String>,
    #[serde(rename = "security_admin_lock")]
    pub security_admin_lock: Option<String>,
    #[serde(rename = "alt_detection")]
    pub alt_detection: Option<String>,
    #[serde(rename = "alt_validation")]
    pub alt_validation: Option<String>,
    #[serde(rename = "verification_warn_threshold")]
    pub verification_warn_threshold: Option<String>,
}

/// The channels the modules set on their own side. They win over the choice
/// made in the journals: without them the page would show a channel where
/// nothing ever arrives.
async fn module_channels(db: &ADb, guild_id: &str) -> Result<ShownModuleChannel, DbErr> {
    // Aegis keeps its settings on the server whose data this one uses.
    let data_id = data_server(db, guild_id).await;
    let (verification, spam, scam, captcha, tag, aegis, admin_lock) = tokio::try_join!(
        channel::<guild::Entity>(
            db,
            guild::Column::VerificationLogChannelId,
            (guild::Column::Id, guild_id),
        ),
        channel::<spam_detection_config::Entity>(
            db,
            spam_detection_config::Column::AlertChannelId,
            (spam_detection_config::Column::GuildId, guild_id),
        ),
        channel::<raid_protection_config::Entity>(
            db,
            raid_protection_config::Column::ScamFilterAlertChannelId,
            (raid_protection_config::Column::GuildId, guild_id),
        ),
        channel::<raid_protection_config::Entity>(
            db,
            raid_protection_config::Column::CaptchaLogChannelId,
            (raid_protection_config::Column::GuildId, guild_id),
        ),
        channel::<tag_automod_config::Entity>(
            db,
            tag_automod_config::Column::AlertChannelId,
            (tag_automod_config::Column::GuildId, guild_id),
        ),
        channel::<aegis_config::Entity>(
            db,
            aegis_config::Column::ReviewChannelId,
            (aegis_config::Column::GuildId, data_id.as_str()),
        ),
        channel::<auto_mod_config::Entity>(
            db,
            auto_mod_config::Column::AdminLockNotifyChannelId,
            (auto_mod_config::Column::GuildId, guild_id),
        ),
    )?;
    Ok(ShownModuleChannel {
        automod_spam: spam.clone(),
        vision_blocked: scam.clone(),
        security_captcha: captcha.clone(),
        automod_tag: tag.clone(),
        aegis_alert: aegis.clone(),
        security_admin_lock: admin_lock.clone(),
        alt_detection: verification.clone(),
        alt_validation: verification.clone(),
        verification_warn_threshold: verification.clone(),
    })
}

/// The channel a settings row names, `None` without a row or a channel.
async fn channel<E: EntityTrait>(
    db: &ADb,
    value: E::Column,
    owner: (E::Column, &str),
) -> Result<Option<String>, DbErr> {
    let channel: Option<Option<String>> = read_column::<E, _>(db, value, owner).await?;
    Ok(channel.flatten())
}
