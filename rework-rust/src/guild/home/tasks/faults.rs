//! What breaks modules without a sound: a permission the bot lacks, a channel
//! or a role deleted since it was chosen.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Preview, Severity, Subject, Task};
use crate::{
    discord::{
        DiscordError,
        permissions::{
            ATTACH_FILES, BAN_MEMBERS, EMBED_LINKS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES,
            MANAGE_NICKNAMES, MANAGE_ROLES, MANAGE_WEBHOOKS, MODERATE_MEMBERS,
            READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_AUDIT_LOG, VIEW_CHANNEL,
        },
        server::{self, Member, Server},
    },
    entities::{dashboard_feature_config as feature, guild},
    guild::{features::sections::Sections, modules},
};

/// The permissions, with the key of their name. Without one of them a sanction
/// isn't applied, a ticket has no channel or the journal stays empty.
const NEEDED: [(u128, &str); 14] = [
    (VIEW_CHANNEL, "api.home_fault_view_channels"),
    (SEND_MESSAGES, "bot.y6_clink_perm_send_messages"),
    (EMBED_LINKS, "bot.y6_clink_perm_embed_links"),
    (ATTACH_FILES, "bot.y6_clink_perm_attach_files"),
    (READ_MESSAGE_HISTORY, "api.home_fault_read_history"),
    (MANAGE_MESSAGES, "bot.y1_audit_perm_manage_messages"),
    (MANAGE_CHANNELS, "bot.y1_audit_perm_manage_channels"),
    (MANAGE_ROLES, "bot.y1_audit_perm_manage_roles"),
    (MANAGE_NICKNAMES, "api.home_fault_manage_nicknames"),
    (MANAGE_WEBHOOKS, "bot.y1_audit_perm_manage_webhooks"),
    (VIEW_AUDIT_LOG, "api.home_fault_view_audit_log"),
    (KICK_MEMBERS, "bot.y1_audit_perm_kick_members"),
    (BAN_MEMBERS, "bot.y1_audit_perm_ban_members"),
    (MODERATE_MEMBERS, "api.home_fault_timeout_members"),
];

/// Where the channels of the modules are chosen.
const CHANNELS_PAGE: &str = "/management/salons";

#[derive(Clone, Copy)]
enum Target {
    Channel,
    Role,
}
use Target::{Channel, Role};

/// A setting of a server naming a channel or a role: its value, the key the
/// page knows it by, what it names, the key of its label and where to change
/// it.
type Reference<'a> = (
    &'a Option<String>,
    &'static str,
    Target,
    &'static str,
    &'static str,
);

/// Kept by hand: some columns name a YouTube channel, others serve no more.
fn references(guild: &guild::Model) -> [Reference<'_>; 30] {
    const SANCTIONS: &str = "/security/sanctions/settings";
    const VERIFICATION: &str = "/security/accounts/verification";
    const TICKETS: &str = "/tickets/config";
    [
        (
            &guild.log_channel_id,
            "logChannelId",
            Channel,
            "bot.setup_step_logs_label",
            "/logs/config",
        ),
        (
            &guild.sanction_alert_channel_id,
            "sanctionAlertChannelId",
            Channel,
            "bot.setup_step_sanction_alerts_label",
            SANCTIONS,
        ),
        (
            &guild.moderator_role_id,
            "moderatorRoleId",
            Role,
            "bot.setup_step_moderator_role_label",
            SANCTIONS,
        ),
        (
            &guild.base_staff_role_id,
            "baseStaffRoleId",
            Role,
            "dashboard.sm_field_base_role",
            CHANNELS_PAGE,
        ),
        (
            &guild.chief_staff_role_id,
            "chiefStaffRoleId",
            Role,
            "api.home_fault_chief_staff_role",
            CHANNELS_PAGE,
        ),
        (
            &guild.regulation_channel_id,
            "regulationChannelId",
            Channel,
            "api.home_fault_rules_channel",
            "/regulation",
        ),
        (
            &guild.regulation_role_id,
            "regulationRoleId",
            Role,
            "api.home_fault_rules_role",
            "/regulation",
        ),
        (
            &guild.public_channel_id,
            "publicChannelId",
            Channel,
            "dashboard.mig_set_welcome",
            "/announcement/welcome",
        ),
        (
            &guild.config_channel_id,
            "configChannelId",
            Channel,
            "api.home_fault_config_channel",
            CHANNELS_PAGE,
        ),
        (
            &guild.staff_announcement_channel_id,
            "staffAnnouncementChannelId",
            Channel,
            "api.home_fault_staff_announcements_channel",
            CHANNELS_PAGE,
        ),
        (
            &guild.meeting_announcement_channel_id,
            "meetingAnnouncementChannelId",
            Channel,
            "api.home_fault_meeting_announcements_channel",
            "/planning/meeting",
        ),
        (
            &guild.meeting_voice_channel_id,
            "meetingVoiceChannelId",
            Channel,
            "api.home_fault_meeting_voice_channel",
            "/planning/meeting",
        ),
        (
            &guild.event_announcement_channel_id,
            "eventAnnouncementChannelId",
            Channel,
            "api.home_fault_event_announcements_channel",
            "/events",
        ),
        (
            &guild.news_channel_id,
            "newsChannelId",
            Channel,
            "api.home_fault_news_channel",
            "/news/configs",
        ),
        (
            &guild.digest_channel_id,
            "digestChannelId",
            Channel,
            "api.home_fault_digest_channel",
            CHANNELS_PAGE,
        ),
        (
            &guild.ticket_category_id,
            "ticketCategoryId",
            Channel,
            "dashboard.mig_set_ticket_category",
            TICKETS,
        ),
        (
            &guild.ticket_channel_id,
            "ticketChannelId",
            Channel,
            "api.home_fault_ticket_panel_channel",
            TICKETS,
        ),
        (
            &guild.ticket_staff_role_id,
            "ticketStaffRoleId",
            Role,
            "api.home_fault_ticket_staff_role",
            TICKETS,
        ),
        (
            &guild.ticket_log_channel_id,
            "ticketLogChannelId",
            Channel,
            "dashboard.mig_set_ticket_logs",
            TICKETS,
        ),
        (
            &guild.ticket_approval_channel_id,
            "ticketApprovalChannelId",
            Channel,
            "api.home_fault_ticket_approval_channel",
            TICKETS,
        ),
        (
            &guild.ticket_archive_category_id,
            "ticketArchiveCategoryId",
            Channel,
            "api.home_fault_ticket_archive_category",
            TICKETS,
        ),
        (
            &guild.recruitment_category_id,
            "recruitmentCategoryId",
            Channel,
            "api.home_fault_recruitment_category",
            "/recruitment",
        ),
        (
            &guild.recruitment_log_channel_id,
            "recruitmentLogChannelId",
            Channel,
            "api.home_fault_recruitment_log_channel",
            "/recruitment",
        ),
        (
            &guild.verification_channel_id,
            "verificationChannelId",
            Channel,
            "dashboard.da_verify_channel",
            VERIFICATION,
        ),
        (
            &guild.verification_role_id,
            "verificationRoleId",
            Role,
            "dashboard.da_verified_role",
            VERIFICATION,
        ),
        (
            &guild.verification_log_channel_id,
            "verificationLogChannelId",
            Channel,
            "api.home_fault_verification_log_channel",
            VERIFICATION,
        ),
        (
            &guild.temp_voice_channel_id,
            "tempVoiceChannelId",
            Channel,
            "api.home_fault_temp_voice_channel",
            "/channels-management",
        ),
        (
            &guild.temp_voice_category_id,
            "tempVoiceCategoryId",
            Channel,
            "api.home_fault_temp_voice_category",
            "/channels-management",
        ),
        (
            &guild.economy_channel_id,
            "economyChannelId",
            Channel,
            "api.home_fault_economy_channel",
            "/economy/config",
        ),
        (
            &guild.drop_channel_id,
            "dropChannelId",
            Channel,
            "api.home_fault_drops_channel",
            "/drops",
        ),
    ]
}

/// The faults of the server; `None` when Discord can't tell.
pub(super) async fn found(db: &ADb, guild_id: &str, sections: &Sections) -> Option<Vec<Task>> {
    let (server, bot) = match tokio::try_join!(server::server(guild_id), bot_in(guild_id)) {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages du serveur invérifiables sans Discord");
            return None;
        }
    };
    let Some(server) = server.as_ref().as_ref() else {
        return Some(Vec::new());
    };
    let lacking = bot
        .as_ref()
        .as_ref()
        .and_then(|bot| lacking_permissions(server, bot));
    let broken = broken_references(db, server, sections)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, guild_id, "réglages du serveur illisibles");
            None
        });
    Some(lacking.into_iter().chain(broken).collect())
}

async fn bot_in(guild_id: &str) -> Result<Arc<Option<Member>>, DiscordError> {
    server::member(guild_id, &server::bot_id().await?).await
}

/// A fault, with all it is made of; nothing without any.
fn fault(key: Subject, href: &str, preview: Vec<Preview>) -> Option<Task> {
    (!preview.is_empty()).then(|| Task {
        key,
        severity: Severity::Critical,
        count: i64::try_from(preview.len()).unwrap_or(i64::MAX),
        mine: None,
        oldest_at: None,
        href: href.to_string(),
        preview,
    })
}

fn lacking_permissions(server: &Server, bot: &Member) -> Option<Task> {
    let lacking = NEEDED
        .iter()
        .filter(|(permission, _)| !server.grants(bot, *permission))
        .map(|(_, label)| {
            let label = t(label).into_owned();
            Preview::new(label.clone(), label, None)
        })
        .collect();
    fault(Subject::BotPermissions, "/security", lacking)
}

async fn broken_references(
    db: &ADb,
    server: &Server,
    sections: &Sections,
) -> Result<Option<Task>, DbErr> {
    let (guild, features) = tokio::try_join!(
        guild::Entity::find_by_id(server.id()).one(db),
        chosen_by_modules(db, server.id()),
    )?;
    let is_gone = |target: Target, id: Option<&str>| {
        id.filter(|id| !id.is_empty())
            .is_some_and(|id| match target {
                Channel => server.channel(id).is_none(),
                Role => !server.roles.iter().any(|role| role.id == id),
            })
    };

    let mut broken = Vec::new();
    // The page of the first one found: the others are reached one by one.
    let mut page = CHANNELS_PAGE;
    if let Some(guild) = &guild {
        for (value, key, target, label, href) in references(guild) {
            if is_gone(target, value.as_deref()) {
                if broken.is_empty() {
                    page = href;
                }
                broken.push(Preview::new(key.to_string(), t(label).into_owned(), None));
            }
        }
    }
    for (key, channel, secondary, required, notified) in &features {
        // A module turned off keeps its settings: they bother nobody.
        if sections.is_off(key) {
            continue;
        }
        let name = modules::find(key).map_or(key.as_str(), |module| module.name.as_str());
        for (part, target, id, label) in [
            ("channel", Channel, channel, "api.home_fault_module_channel"),
            (
                "secondary",
                Channel,
                secondary,
                "api.home_fault_module_secondary_channel",
            ),
            (
                "role",
                Role,
                required,
                "api.home_fault_module_required_role",
            ),
            (
                "notify",
                Role,
                notified,
                "api.home_fault_module_notified_role",
            ),
        ] {
            if is_gone(target, id.as_deref()) {
                let label = format!("{name} · {}", t(label));
                broken.push(Preview::new(format!("{key}:{part}"), label, None));
            }
        }
    }
    Ok(fault(Subject::BrokenReferences, page, broken))
}

/// The key of a module, its two channels, the role it asks for and the one it
/// tells.
type Chosen = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

async fn chosen_by_modules(db: &ADb, guild_id: &str) -> Result<Vec<Chosen>, DbErr> {
    use feature::{Column, Entity};
    Entity::find()
        .select_only()
        .columns([
            Column::FeatureKey,
            Column::ChannelId,
            Column::SecondaryChannelId,
            Column::RequiredRoleId,
            Column::NotificationRoleId,
        ])
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Enabled.eq(true))
        .into_tuple()
        .all(db)
        .await
}
