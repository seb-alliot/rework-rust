//! What the names of the channels say. A name is a hint, not a proof: each finding names
//! the channels it speaks of, and the staff decides.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Entity, Finding, Work};
use crate::{
    Site,
    patterns::{LOGS, OPEN_TICKET, ROLES, RULES, TICKET_PANEL, TICKETS, WELCOME},
};
use base_discord::server_content::{
    automod_rules,
    server::{Channel, Server, kind},
};
use entities_servers::guild::Column;

/// Past it, the page would list them for nothing.
const MOST_SHOWN: usize = 10;

/// The channels whose messages may tell more, in the order to look at them.
pub struct ToRead<'a> {
    pub welcome: Vec<&'a Channel>,
    pub rules: Vec<&'a Channel>,
    pub ticket_panel: Vec<&'a Channel>,
    pub roles: Vec<&'a Channel>,
}

fn named<'a>(server: &'a Server, of_kind: u8, pattern: &Regex) -> Vec<&'a Channel> {
    let channels = server.channels.iter();
    channels
        .filter(|channel| channel.kind == of_kind && pattern.is_match(&channel.name))
        .collect()
}

/// `first`, then the others, each once.
fn after<'a>(first: Option<&'a Channel>, others: Vec<&'a Channel>) -> Vec<&'a Channel> {
    let mut channels: Vec<&Channel> = first.into_iter().collect();
    for channel in others {
        if !channels.iter().any(|known| known.id == channel.id) {
            channels.push(channel);
        }
    }
    channels
}

pub fn to_read(server: &Server) -> ToRead<'_> {
    let of_discord = |id: &Option<String>| id.as_deref().and_then(|id| server.channel(id));
    let protection = &server.protection;
    let mut welcome = named(server, kind::TEXT, &WELCOME);
    let system = of_discord(&protection.system_channel_id);
    if let Some(system) = system.filter(|one| !welcome.iter().any(|known| known.id == one.id)) {
        welcome.push(system);
    }
    // The panel isn't among the open tickets.
    let is_panel = |channel: &&Channel| {
        let name = &channel.name;
        channel.kind == kind::TEXT
            && (TICKETS.is_match(name) || TICKET_PANEL.is_match(name))
            && !OPEN_TICKET.is_match(name)
    };
    ToRead {
        welcome,
        rules: after(
            of_discord(&protection.rules_channel_id),
            named(server, kind::TEXT, &RULES),
        ),
        ticket_panel: server.channels.iter().filter(is_panel).collect(),
        roles: named(server, kind::TEXT, &ROLES),
    }
}

/// A finding about `channels`, whose detail names the first one.
struct AboutChannels {
    key: &'static str,
    feature: &'static str,
    title: String,
    detail: &'static str,
    /// What is done with the first one: the text that says it, and the setting.
    action: Option<(&'static str, Column)>,
}

impl AboutChannels {
    /// `None` without a channel.
    fn found(self, channels: &[&Channel]) -> Option<Finding> {
        let first = channels.first()?;
        let setting = |(_, column)| Work::Setting(column, first.id.clone());
        Some(Finding {
            key: self.key.to_string(),
            feature: self.feature,
            title: self.title,
            detail: tf(self.detail, &[&first.name]),
            action: self.action.map(|(said, _)| text(said)),
            entities: channels
                .iter()
                .map(|channel| Entity::from(*channel))
                .collect(),
            payload: None,
            work: self.action.map(setting),
        })
    }
}

fn text(key: &str) -> String {
    t(key).into_owned()
}

pub async fn find(site: Site<'_>) -> Vec<Finding> {
    let server = site.server;
    let mut found = Vec::new();

    let category = AboutChannels {
        key: "tickets.category",
        feature: "tickets",
        title: text("api.migration_ticket_category_title"),
        detail: "api.migration_ticket_category_detail",
        action: Some((
            "api.migration_ticket_category_action",
            Column::TicketCategoryId,
        )),
    };
    found.extend(category.found(&named(server, kind::CATEGORY, &TICKETS)));

    let open = named(server, kind::TEXT, &OPEN_TICKET);
    if !open.is_empty() {
        found.push(Finding {
            key: "tickets.open".to_string(),
            feature: "tickets",
            title: tf("api.migration_open_tickets_title", &[open.len()]),
            detail: text("api.migration_open_tickets_detail"),
            // Their history is in the other bot.
            action: None,
            entities: shown(open.iter().map(|channel| Entity::from(*channel))),
            payload: None,
            work: None,
        });
    }

    let welcome = AboutChannels {
        key: "welcome.channel",
        feature: "welcome",
        title: text("api.migration_welcome_channel_title"),
        detail: "api.migration_welcome_channel_detail",
        action: Some((
            "api.migration_welcome_channel_action",
            Column::PublicChannelId,
        )),
    };
    found.extend(welcome.found(&named(server, kind::TEXT, &WELCOME)));

    let roles = AboutChannels {
        key: "reactionRoles.channel",
        feature: "reactionRoles",
        title: text("api.migration_role_channel_title"),
        detail: "api.migration_role_channel_detail",
        // Which emoji gives which role is in the other bot.
        action: None,
    };
    found.extend(roles.found(&named(server, kind::TEXT, &ROLES)));

    found.extend(automod_of_discord(server.id()).await);

    let logs = AboutChannels {
        key: "logs.channel",
        feature: "stats",
        title: text("api.migration_log_channel_title"),
        detail: "api.migration_log_channel_detail",
        action: Some(("api.migration_log_channel_action", Column::LogChannelId)),
    };
    found.extend(logs.found(&named(server, kind::TEXT, &LOGS)));
    found
}

fn shown(entities: impl Iterator<Item = Entity>) -> Vec<Entity> {
    entities.take(MOST_SHOWN).collect()
}

/// The rules Discord itself applies. Without the permission to read them, nothing is told.
async fn automod_of_discord(guild_id: &str) -> Option<Finding> {
    let rules = match automod_rules::all(guild_id).await {
        Ok(rules) => rules,
        Err(error) => {
            tracing::info!(%error, guild_id, "règles AutoMod de Discord illisibles");
            return None;
        }
    };
    let enabled: Vec<_> = rules.into_iter().filter(|rule| rule.enabled).collect();
    if enabled.is_empty() {
        return None;
    }
    Some(Finding {
        key: "automod.native".to_string(),
        feature: "automod",
        title: tf("api.migration_automod_title", &[enabled.len()]),
        detail: text("api.migration_automod_detail"),
        action: None,
        entities: shown(enabled.into_iter().map(|rule| Entity {
            id: rule.id,
            name: rule.name,
        })),
        payload: None,
        work: None,
    })
}
