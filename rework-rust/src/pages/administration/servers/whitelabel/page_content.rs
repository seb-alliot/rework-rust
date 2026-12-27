//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    OF_SERVER, PATH,
    bot_answers::{CustomBot, Detailed, Instance},
};
use administration_frame::figures::Fact;
use tools::{
    forms::form_choices::Choice,
    page::page_links::query_of,
    writing::translated_texts::{Texts, text, text_with},
};

/// What `pages/administration/whitelabel.html` shows.
#[derive(Serialize)]
pub(super) struct InstancesPage {
    /// Why there is no list, or not the instance asked.
    pub(super) failures: Vec<String>,
    pub(super) rows: Vec<Row>,
    pub(super) panel: Option<Panel>,
    /// Said once one is made, its name read in the answer.
    pub(super) created: String,
    pub(super) text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Row {
    id: String,
    name: String,
    slug: String,
    logo: Option<String>,
    /// Of the client's brand, not of the theme.
    tint: String,
    /// The server whose own bot it is.
    custom: Option<String>,
    servers: String,
    address: String,
    port: Option<String>,
    state: Option<BotState>,
    is_on: bool,
    turn_on: String,
    /// What its switch does and says, and asks first when a server would be left
    /// without any bot.
    action: &'static str,
    turned: String,
    stop_question: Option<String>,
    remove: String,
    remove_question: String,
    details: String,
    opens: String,
}

#[derive(Serialize)]
pub(super) struct BotState {
    pub(super) label: String,
    pub(super) error: Option<String>,
}

/// An instance opened beside the list.
#[derive(Serialize)]
pub(super) struct Panel {
    id: String,
    name: String,
    slug: String,
    facts: Vec<Fact>,
    is_custom: bool,
    served: Vec<Choice>,
    count: String,
    is_full: bool,
    /// Those it may serve; `None` when the bot doesn't list its servers.
    others: Option<Vec<Choice>>,
}

impl Row {
    pub(super) fn of(instance: Instance) -> Self {
        let name = [("name", instance.name.as_str())];
        let custom = instance.custom_bot.as_ref();
        let color = &instance.brand_color;
        let about = text_with("cns_wl_delete_desc", &[("slug", &instance.slug)]);
        let mut remove_question = format!("{}\n{about}", text_with("cns_wl_delete_title", &name));
        if let Some(bot) = custom {
            let lost = text_with("cns_wl_delete_custom", &[("server", bot.server())]);
            remove_question.push_str("\n• ");
            remove_question.push_str(&lost);
            if bot.switched {
                remove_question.push_str("\n• ");
                remove_question.push_str(&text("cns_wl_delete_switched"));
            }
        }
        let stopped = custom.filter(|bot| instance.enabled && bot.switched);
        let address = match custom {
            Some(bot) => (bot.domain.as_ref(), "cns_wl_no_domain"),
            None => (instance.dashboard_url.as_ref(), "cns_wl_by_default"),
        };
        Self {
            tint: format!("background: {color}20; color: {color}"),
            custom: custom.map(|bot| bot.server().to_string()),
            servers: format!("{}/{}", instance.guild_count, instance.max_guilds),
            address: address.0.cloned().unwrap_or_else(|| text(address.1)),
            port: instance
                .api_port
                .filter(|port| *port != 0)
                .map(|port| text_with("cns_wl_port_named", &[("port", &port.to_string())])),
            state: custom.map(CustomBot::state),
            is_on: instance.enabled,
            turn_on: text_with("cns_wl_turn_on", &name),
            action: if instance.enabled { "stop" } else { "start" },
            turned: text_with(
                if instance.enabled {
                    "awl_instance_disabled"
                } else {
                    "awl_instance_enabled"
                },
                &name,
            ),
            stop_question: stopped.map(|bot| {
                let title = text_with("cns_wl_stop_title", &[("server", bot.server())]);
                format!("{title}\n{}", text("cns_wl_stop_desc"))
            }),
            remove: text_with("cns_wl_delete_named", &name),
            remove_question,
            details: text_with("cns_wl_details_named", &name),
            opens: format!("{PATH}{}", query_of(&[("open", &instance.id)])),
            logo: instance.brand_logo_url.filter(|url| !url.is_empty()),
            id: instance.id,
            name: instance.name,
            slug: instance.slug,
        }
    }
}

impl Panel {
    /// `servers`: those the bot is on, for their names.
    pub(super) fn of(instance: Detailed, servers: Option<Vec<Choice>>) -> Self {
        let is_custom = instance.slug.starts_with(OF_SERVER);
        let address = instance.dashboard_url.filter(|url| !url.is_empty());
        let mut facts = vec![Fact::code("cns_wl_client_id", instance.discord_client_id)];
        // The one of a server's own bot is sealed: its end isn't the token's.
        if !is_custom {
            facts.push(Fact::code("cns_wl_token", instance.discord_token));
        }
        facts.push(Fact::said(
            "cns_wl_dashboard_url",
            address.unwrap_or_else(|| text("cns_wl_by_default")),
        ));
        facts.push(Fact::code("cns_wl_owner", instance.owner_id));

        let known = servers.iter().flatten();
        let known: HashMap<&str, &str> = known
            .map(|server| (server.id.as_str(), server.name.as_str()))
            .collect();
        let served: Vec<Choice> = instance
            .guilds
            .into_iter()
            .map(|served| Choice {
                name: known
                    .get(served.id.as_str())
                    .copied()
                    .unwrap_or_default()
                    .to_string(),
                id: served.id,
            })
            .collect();
        let ids: HashSet<&str> = served.iter().map(|one| one.id.as_str()).collect();
        Self {
            facts,
            is_custom,
            count: format!("{}/{}", served.len(), instance.max_guilds),
            is_full: served.len() as i64 >= instance.max_guilds,
            others: servers.map(|servers| {
                servers
                    .into_iter()
                    .filter(|server| !ids.contains(server.id.as_str()))
                    .collect()
            }),
            served,
            id: instance.id,
            name: instance.name,
            slug: instance.slug,
        }
    }
}
