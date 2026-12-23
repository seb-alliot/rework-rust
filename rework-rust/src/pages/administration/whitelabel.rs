//! `/admin/whitelabel`: the bots Kotbo runs under another name, and the
//! servers' own ones, as `admin/WhiteLabel.svelte`. `?open=` shows one beside
//! the list, with the servers it serves.
use runique::prelude::*;

use super::{console::Console, figures::Fact, visit::Visit};
use crate::{
    administration::whitelabel as instances,
    pages::dashboard::shared::{
        form_choices::Choice,
        page_links::query_of,
        route_answers::{path_with, read_long_answer_or_say},
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/administration/whitelabel.html";
const PATH: &str = "/admin/whitelabel";
/// What the name of a server's own bot starts with.
const OF_SERVER: &str = "cb-";

const TEXTS: &[&str] = &[
    "awl_guild_attached",
    "awl_guild_detached",
    "awl_instance_deleted",
    "cns_actions",
    "cns_wl_active",
    "cns_wl_attach",
    "cns_wl_attach_ph",
    "cns_wl_attached",
    "cns_wl_attached_none",
    "cns_wl_brand",
    "cns_wl_brand_color",
    "cns_wl_brand_color_hex",
    "cns_wl_brand_footer",
    "cns_wl_brand_logo",
    "cns_wl_brand_name",
    "cns_wl_brand_name_ph",
    "cns_wl_client_id",
    "cns_wl_client_secret",
    "cns_wl_create",
    "cns_wl_custom_about",
    "cns_wl_custom_bot",
    "cns_wl_dashboard",
    "cns_wl_dashboard_url",
    "cns_wl_delete",
    "cns_wl_detach",
    "cns_wl_details",
    "cns_wl_discord_app",
    "cns_wl_full",
    "cns_wl_instance",
    "cns_wl_max_servers",
    "cns_wl_name",
    "cns_wl_name_ph",
    "cns_wl_new",
    "cns_wl_new_title",
    "cns_wl_none",
    "cns_wl_none_desc",
    "cns_wl_owner",
    "cns_wl_owner_id",
    "cns_wl_port",
    "cns_wl_redirect_uri",
    "cns_wl_servers",
    "cns_wl_servers_unknown",
    "cns_wl_slug",
    "cns_wl_slug_ph",
    "cns_wl_stop",
    "cns_wl_token",
    "common_close",
    "common_delete",
    "common_reason_fill_field",
    "d7_cancel",
];

#[derive(Deserialize)]
pub struct Asked {
    /// The instance shown beside the list.
    open: Option<String>,
}

#[derive(Deserialize)]
struct Instances {
    instances: Vec<Instance>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    id: String,
    slug: String,
    name: String,
    enabled: bool,
    dashboard_url: Option<String>,
    api_port: Option<i64>,
    brand_color: String,
    brand_logo_url: Option<String>,
    max_guilds: i64,
    guild_count: i64,
    custom_bot: Option<CustomBot>,
}

/// A server's own bot, set from the page of its identity.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomBot {
    guild_id: String,
    guild_name: Option<String>,
    is_running: bool,
    last_error: Option<String>,
    domain: Option<String>,
    /// It serves the server: Kotbo left it.
    switched: bool,
}

#[derive(Deserialize)]
struct Details {
    instance: Detailed,
}

/// Its secrets come masked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detailed {
    id: String,
    slug: String,
    name: String,
    discord_client_id: String,
    discord_token: String,
    dashboard_url: Option<String>,
    owner_id: String,
    max_guilds: i64,
    guilds: Vec<Served>,
}

#[derive(Deserialize)]
struct Served {
    id: String,
}

/// Every server the bot is on.
#[derive(Deserialize)]
struct Servers {
    guilds: Vec<Choice>,
}

/// What `pages/administration/whitelabel.html` shows.
#[derive(Serialize)]
struct InstancesPage {
    /// Why there is no list, or not the instance asked.
    failures: Vec<String>,
    rows: Vec<Row>,
    panel: Option<Panel>,
    /// Said once one is made, its name read in the answer.
    created: String,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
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
struct BotState {
    label: String,
    error: Option<String>,
}

/// An instance opened beside the list.
#[derive(Serialize)]
struct Panel {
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

pub async fn whitelabel(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let list = instances::read(visit.engine(), visit.admin());
    let (list, opened) = tokio::join!(
        read_long_answer_or_say::<Instances>(list),
        opened(&visit, asked.open.as_deref()),
    );
    let mut failures = Vec::new();
    let list = list.unwrap_or_else(|why| {
        failures.push(why);
        Instances {
            instances: Vec::new(),
        }
    });
    let panel = match opened.transpose() {
        Ok(panel) => panel,
        Err(why) => {
            failures.push(why);
            None
        }
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_wl_desc"));
    let page = InstancesPage {
        failures,
        rows: list.instances.into_iter().map(Row::of).collect(),
        panel,
        created: text_with("awl_instance_created", &[("name", "{instance.name}")]),
        text: texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "whitelabel", &page).await
}

async fn opened(visit: &Visit, id: Option<&str>) -> Option<Result<Panel, String>> {
    let id = id.filter(|id| !id.is_empty())?;
    let details = async {
        instances::read_one(visit.engine(), visit.admin(), path_with("instance_id", id)?).await
    };
    let (details, servers) = tokio::join!(
        read_long_answer_or_say::<Details>(details),
        visit.ask_bot::<Servers>("/api/admin/guilds"),
    );
    Some(details.map(|details| Panel::of(details.instance, servers.map(|answer| answer.guilds))))
}

impl CustomBot {
    fn server(&self) -> &str {
        self.guild_name.as_deref().unwrap_or(&self.guild_id)
    }

    /// `En ligne · sert le serveur`.
    fn state(&self) -> BotState {
        let error = self.last_error.clone().filter(|error| !error.is_empty());
        let state = if error.is_some() {
            "cns_wl_failing"
        } else if self.is_running {
            "cns_wl_online"
        } else {
            "cns_wl_stopped"
        };
        let served = if self.switched {
            "cns_wl_serves"
        } else {
            "cns_wl_kotbo_there"
        };
        BotState {
            label: format!("{} · {}", text(state), text(served)),
            error,
        }
    }
}

impl Row {
    fn of(instance: Instance) -> Self {
        let name = [("name", instance.name.as_str())];
        let custom = instance.custom_bot.as_ref();
        let color = &instance.brand_color;
        let about = text_with("cns_wl_delete_desc", &[("slug", &instance.slug)]);
        let mut remove_question = format!("{}\n{about}", text_with("cns_wl_delete_title", &name));
        if let Some(bot) = custom {
            let lost = text_with("cns_wl_delete_custom", &[("server", bot.server())]);
            remove_question += &format!("\n• {lost}");
            if bot.switched {
                remove_question += &format!("\n• {}", text("cns_wl_delete_switched"));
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
    fn of(instance: Detailed, servers: Option<Vec<Choice>>) -> Self {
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

        let known = servers.as_deref().unwrap_or_default();
        let served: Vec<Choice> = instance
            .guilds
            .into_iter()
            .map(|served| {
                let known = known.iter().find(|server| server.id == served.id);
                Choice {
                    name: known.map(|server| server.name.clone()).unwrap_or_default(),
                    id: served.id,
                }
            })
            .collect();
        Self {
            facts,
            is_custom,
            count: format!("{}/{}", served.len(), instance.max_guilds),
            is_full: served.len() as i64 >= instance.max_guilds,
            others: servers.map(|servers| {
                servers
                    .into_iter()
                    .filter(|server| !served.iter().any(|one| one.id == server.id))
                    .collect()
            }),
            served,
            id: instance.id,
            name: instance.name,
            slug: instance.slug,
        }
    }
}
