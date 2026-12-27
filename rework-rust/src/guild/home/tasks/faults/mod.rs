//! What breaks modules without a sound: a permission the bot lacks, a channel
//! or a role deleted since it was chosen.
mod chosen_by_modules;
mod references;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Preview, Severity, Subject, Task};
use Target::{Channel, Role};
use base_discord::{
    DiscordError,
    rights::permissions::{
        ATTACH_FILES, BAN_MEMBERS, EMBED_LINKS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES,
        MANAGE_NICKNAMES, MANAGE_ROLES, MANAGE_WEBHOOKS, MODERATE_MEMBERS, READ_MESSAGE_HISTORY,
        SEND_MESSAGES, VIEW_AUDIT_LOG, VIEW_CHANNEL,
    },
    server_content::server::{self, Member, Server},
};
use chosen_by_modules::chosen_by_modules;
use entities_servers::guild;
use guild_core::{features::sections::Sections, modules};
use references::{ChosenByServer, REFERENCES, Target};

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

/// The faults of the server; `None` when Discord can't tell.
pub(super) async fn find_faults(
    db: &ADb,
    guild_id: &str,
    sections: &Sections,
) -> Option<Vec<Task>> {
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
        guild::Entity::find_by_id(server.id())
            .into_partial_model::<ChosenByServer>()
            .one(db),
        chosen_by_modules(db, server.id()),
    )?;
    let channels: HashSet<&str> = server.channels.iter().map(|one| one.id.as_str()).collect();
    let roles: HashSet<&str> = server.roles.iter().map(|role| role.id.as_str()).collect();
    let is_gone = |target: Target, id: Option<&str>| {
        id.filter(|id| !id.is_empty())
            .is_some_and(|id| match target {
                Channel => !channels.contains(id),
                Role => !roles.contains(id),
            })
    };

    let mut broken = Vec::new();
    // The page of the first one found: the others are reached one by one.
    let mut page = CHANNELS_PAGE;
    if let Some(guild) = &guild {
        for chosen in &REFERENCES {
            if is_gone(chosen.target, (chosen.value)(guild).as_deref()) {
                if broken.is_empty() {
                    page = chosen.page;
                }
                let label = t(chosen.label).into_owned();
                broken.push(Preview::new(chosen.key.to_string(), label, None));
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
