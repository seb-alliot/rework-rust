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

/// A name shown to the reader.
#[derive(Clone, Copy)]
enum Label {
    /// Written in every language of the dashboard.
    Key(&'static str),
    /// Only known in French so far, as the bot says it.
    French(&'static str),
}
use Label::{French, Key};

impl Label {
    /// In the language of the moment.
    fn text(self) -> String {
        match self {
            Key(key) => t(key).into_owned(),
            French(text) => text.to_string(),
        }
    }
}

/// Without one of them a sanction isn't applied, a ticket has no channel or
/// the journal stays empty.
const NEEDED: [(u128, Label); 14] = [
    (VIEW_CHANNEL, French("Voir les salons")),
    (SEND_MESSAGES, Key("bot.y6_clink_perm_send_messages")),
    (EMBED_LINKS, Key("bot.y6_clink_perm_embed_links")),
    (ATTACH_FILES, Key("bot.y6_clink_perm_attach_files")),
    (
        READ_MESSAGE_HISTORY,
        French("Voir l'historique des messages"),
    ),
    (MANAGE_MESSAGES, Key("bot.y1_audit_perm_manage_messages")),
    (MANAGE_CHANNELS, Key("bot.y1_audit_perm_manage_channels")),
    (MANAGE_ROLES, Key("bot.y1_audit_perm_manage_roles")),
    (MANAGE_NICKNAMES, French("Gérer les pseudos")),
    (MANAGE_WEBHOOKS, Key("bot.y1_audit_perm_manage_webhooks")),
    (VIEW_AUDIT_LOG, French("Voir les logs du serveur")),
    (KICK_MEMBERS, Key("bot.y1_audit_perm_kick_members")),
    (BAN_MEMBERS, Key("bot.y1_audit_perm_ban_members")),
    (
        MODERATE_MEMBERS,
        French("Exclure temporairement des membres"),
    ),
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
/// page knows it by, what it names, its label and where to change it.
type Reference<'a> = (
    &'a Option<String>,
    &'static str,
    Target,
    Label,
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
            Key("bot.setup_step_logs_label"),
            "/logs/config",
        ),
        (
            &guild.sanction_alert_channel_id,
            "sanctionAlertChannelId",
            Channel,
            Key("bot.setup_step_sanction_alerts_label"),
            SANCTIONS,
        ),
        (
            &guild.moderator_role_id,
            "moderatorRoleId",
            Role,
            Key("bot.setup_step_moderator_role_label"),
            SANCTIONS,
        ),
        (
            &guild.base_staff_role_id,
            "baseStaffRoleId",
            Role,
            Key("dashboard.sm_field_base_role"),
            CHANNELS_PAGE,
        ),
        (
            &guild.chief_staff_role_id,
            "chiefStaffRoleId",
            Role,
            French("Rôle chef du staff"),
            CHANNELS_PAGE,
        ),
        (
            &guild.regulation_channel_id,
            "regulationChannelId",
            Channel,
            French("Salon du règlement"),
            "/regulation",
        ),
        (
            &guild.regulation_role_id,
            "regulationRoleId",
            Role,
            French("Rôle du règlement"),
            "/regulation",
        ),
        (
            &guild.public_channel_id,
            "publicChannelId",
            Channel,
            Key("dashboard.mig_set_welcome"),
            "/announcement/welcome",
        ),
        (
            &guild.config_channel_id,
            "configChannelId",
            Channel,
            French("Salon de configuration"),
            CHANNELS_PAGE,
        ),
        (
            &guild.staff_announcement_channel_id,
            "staffAnnouncementChannelId",
            Channel,
            French("Salon des annonces staff"),
            CHANNELS_PAGE,
        ),
        (
            &guild.meeting_announcement_channel_id,
            "meetingAnnouncementChannelId",
            Channel,
            French("Salon des annonces de réunion"),
            "/planning/meeting",
        ),
        (
            &guild.meeting_voice_channel_id,
            "meetingVoiceChannelId",
            Channel,
            French("Salon vocal des réunions"),
            "/planning/meeting",
        ),
        (
            &guild.event_announcement_channel_id,
            "eventAnnouncementChannelId",
            Channel,
            French("Salon des annonces d’événements"),
            "/events",
        ),
        (
            &guild.news_channel_id,
            "newsChannelId",
            Channel,
            French("Salon des actualités"),
            "/news/configs",
        ),
        (
            &guild.digest_channel_id,
            "digestChannelId",
            Channel,
            French("Salon du résumé"),
            CHANNELS_PAGE,
        ),
        (
            &guild.ticket_category_id,
            "ticketCategoryId",
            Channel,
            Key("dashboard.mig_set_ticket_category"),
            TICKETS,
        ),
        (
            &guild.ticket_channel_id,
            "ticketChannelId",
            Channel,
            French("Salon du panneau de tickets"),
            TICKETS,
        ),
        (
            &guild.ticket_staff_role_id,
            "ticketStaffRoleId",
            Role,
            French("Rôle staff des tickets"),
            TICKETS,
        ),
        (
            &guild.ticket_log_channel_id,
            "ticketLogChannelId",
            Channel,
            Key("dashboard.mig_set_ticket_logs"),
            TICKETS,
        ),
        (
            &guild.ticket_approval_channel_id,
            "ticketApprovalChannelId",
            Channel,
            French("Salon de validation des tickets"),
            TICKETS,
        ),
        (
            &guild.ticket_archive_category_id,
            "ticketArchiveCategoryId",
            Channel,
            French("Catégorie d'archive des tickets"),
            TICKETS,
        ),
        (
            &guild.recruitment_category_id,
            "recruitmentCategoryId",
            Channel,
            French("Catégorie du recrutement"),
            "/recruitment",
        ),
        (
            &guild.recruitment_log_channel_id,
            "recruitmentLogChannelId",
            Channel,
            French("Salon de logs du recrutement"),
            "/recruitment",
        ),
        (
            &guild.verification_channel_id,
            "verificationChannelId",
            Channel,
            Key("dashboard.da_verify_channel"),
            VERIFICATION,
        ),
        (
            &guild.verification_role_id,
            "verificationRoleId",
            Role,
            Key("dashboard.da_verified_role"),
            VERIFICATION,
        ),
        (
            &guild.verification_log_channel_id,
            "verificationLogChannelId",
            Channel,
            French("Salon de logs de vérification"),
            VERIFICATION,
        ),
        (
            &guild.temp_voice_channel_id,
            "tempVoiceChannelId",
            Channel,
            French("Salon des vocaux temporaires"),
            "/channels-management",
        ),
        (
            &guild.temp_voice_category_id,
            "tempVoiceCategoryId",
            Channel,
            French("Catégorie des vocaux temporaires"),
            "/channels-management",
        ),
        (
            &guild.economy_channel_id,
            "economyChannelId",
            Channel,
            French("Salon de l'économie"),
            "/economy/config",
        ),
        (
            &guild.drop_channel_id,
            "dropChannelId",
            Channel,
            French("Salon des drops"),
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
        .map(|(_, label)| Preview::new(label.text(), label.text(), None))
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
                broken.push(Preview::new(key.to_string(), label.text(), None));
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
            ("channel", Channel, channel, "salon"),
            ("secondary", Channel, secondary, "salon secondaire"),
            ("role", Role, required, "rôle requis"),
            ("notify", Role, notified, "rôle prévenu"),
        ] {
            if is_gone(target, id.as_deref()) {
                let label = format!("{name} · {label}");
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
