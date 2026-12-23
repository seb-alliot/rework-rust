//! `/dashboard/{guild_id}/command-access`: who may use each of the bot's
//! commands. `?q=` and `?filter=` choose those shown, `?command=` opens one.
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/command_access.html";
const PATH: &str = "/command-access";
const MODULE: &str = "commands";

const TEXTS: &[&str] = &[
    "commands_advanced",
    "commands_badge_disabled",
    "commands_bulk_disable",
    "commands_bulk_enable",
    "commands_channels_allowed",
    "commands_clear_all",
    "commands_disabled_notice",
    "commands_info_discord",
    "commands_no_results",
    "commands_page_desc",
    "commands_page_title",
    "commands_ph_user_id",
    "commands_roles_all",
    "commands_roles_allowed",
    "commands_roles_blocked",
    "commands_roles_hint",
    "commands_search_ph",
    "commands_sec_members",
    "commands_tab_structure",
    "commands_users_allow_btn",
    "commands_users_block_btn",
    "common_back",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_save",
];

const ALL: &str = "all";
const RESTRICTED: &str = "active";
const OFF: &str = "disabled";
/// The filters: how the address or the bot names them, and their text.
const FILTERS: [(&str, &str); 9] = [
    (ALL, "commands_cat_all"),
    ("Administration", "commands_cat_admin"),
    ("Modération", "commands_cat_moderation"),
    ("Économie", "commands_cat_economy"),
    ("Utilitaire", "commands_cat_utility"),
    ("Communauté", "commands_cat_community"),
    ("Fun", "commands_cat_fun"),
    (RESTRICTED, "commands_filter_active"),
    (OFF, "commands_filter_disabled"),
];

/// Discord's types of options that are commands of their own.
const SUBCOMMANDS: [u8; 2] = [1, 2];

#[derive(Default, Deserialize)]
pub struct Asked {
    q: Option<String>,
    filter: Option<String>,
    command: Option<String>,
}

/// `/state`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    #[serde(default)]
    command_catalog: Vec<Command>,
    #[serde(default)]
    command_restrictions: Vec<Rule>,
}

#[derive(Deserialize)]
struct Command {
    name: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    description: String,
    category: Option<String>,
    #[serde(default)]
    options: Vec<CommandOption>,
}

#[derive(Deserialize)]
struct CommandOption {
    name: String,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    description: String,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    options: Vec<CommandOption>,
}

/// Who may use a command, as the bot keeps it. They are saved all at once.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    command_name: String,
    enabled: bool,
    allowed_channel_ids: Vec<String>,
    blocked_channel_ids: Vec<String>,
    allowed_role_ids: Vec<String>,
    blocked_role_ids: Vec<String>,
    allowed_user_ids: Vec<String>,
    blocked_user_ids: Vec<String>,
}

/// What `pages/dashboard/configuration/command_access.html` shows.
#[derive(Serialize)]
struct CommandAccessPage {
    may_configure: bool,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    commands: Option<Commands>,
    opened: Option<Opened>,
    text: Texts,
}

#[derive(Serialize)]
struct Commands {
    figures: Vec<String>,
    query: String,
    filter: String,
    filters: Vec<Filter>,
    cards: Vec<Card>,
    /// Said above the switch of every command shown, when they are filtered.
    shown: Option<String>,
    /// The rules of the commands that aren't shown.
    others: Vec<Rule>,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Card {
    name: String,
    description: String,
    switch_label: String,
    is_on: bool,
    restrictions: usize,
    /// `None` for a command open to everyone.
    rule: Option<Rule>,
}

/// The command `?command=` names.
#[derive(Serialize)]
struct Opened {
    card: Card,
    rule: Rule,
    others: Vec<Rule>,
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    allowed_users: String,
    blocked_users: String,
    usages: Vec<Usage>,
}

/// A command as it is typed.
#[derive(Serialize)]
struct Usage {
    typed: String,
    description: String,
}

pub async fn command_access(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_state::<State>(&visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = CommandAccessPage {
        may_configure: state.may_configure(MODULE),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        commands: None,
        opened: None,
        text: texts(TEXTS),
    };
    if let Some(State {
        mut command_catalog,
        mut command_restrictions,
    }) = answer
    {
        command_restrictions.retain(|rule| !rule.enabled || rule.restrictions() > 0);
        let opened = asked.command.as_ref().and_then(|name| {
            command_catalog
                .iter()
                .position(|command| command.name == *name)
        });
        match opened {
            Some(at) => {
                let command = command_catalog.swap_remove(at);
                page.opened = Some(Opened::of(&visit, command, command_restrictions).await);
            }
            None => {
                page.commands = Some(Commands::of(
                    command_catalog,
                    command_restrictions,
                    &asked,
                    &page.address,
                ));
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "command_access", &page).await)
}

impl Rule {
    fn open_to_all(command: &str) -> Self {
        Self {
            command_name: command.to_owned(),
            enabled: true,
            allowed_channel_ids: Vec::new(),
            blocked_channel_ids: Vec::new(),
            allowed_role_ids: Vec::new(),
            blocked_role_ids: Vec::new(),
            allowed_user_ids: Vec::new(),
            blocked_user_ids: Vec::new(),
        }
    }

    fn restrictions(&self) -> usize {
        [
            &self.allowed_channel_ids,
            &self.blocked_channel_ids,
            &self.allowed_role_ids,
            &self.blocked_role_ids,
            &self.allowed_user_ids,
            &self.blocked_user_ids,
        ]
        .into_iter()
        .map(Vec::len)
        .sum()
    }
}

impl Command {
    fn card(&self, rule: Option<Rule>) -> Card {
        let description = [&self.description, &self.label]
            .into_iter()
            .find(|said| !said.is_empty());
        Card {
            description: description
                .cloned()
                .unwrap_or_else(|| text("commands_no_desc")),
            switch_label: text_with("commands_toggle_aria", &[("name", &self.name)]),
            is_on: rule.as_ref().is_none_or(|rule| rule.enabled),
            restrictions: rule.as_ref().map_or(0, Rule::restrictions),
            rule,
            name: self.name.clone(),
        }
    }

    /// `search` in lower case.
    fn matches(&self, search: &str) -> bool {
        [&self.name, &self.label, &self.description]
            .into_iter()
            .any(|said| said.to_lowercase().contains(search))
    }

    fn usages(&self) -> Vec<Usage> {
        let name = format!("/{}", self.name);
        let subcommands: Vec<_> = self
            .options
            .iter()
            .filter(|option| SUBCOMMANDS.contains(&option.kind))
            .map(|option| Usage {
                typed: typed(&format!("{name} {}", option.name), &option.options),
                description: option.description.clone(),
            })
            .collect();
        if subcommands.is_empty() && !self.options.is_empty() {
            return vec![Usage {
                typed: typed(&name, &self.options),
                description: String::new(),
            }];
        }
        subcommands
    }
}

/// `/name <required> [optional]`.
fn typed(name: &str, options: &[CommandOption]) -> String {
    let parameters = options
        .iter()
        .filter(|option| !SUBCOMMANDS.contains(&option.kind))
        .map(|option| {
            if option.required {
                format!(" <{}>", option.name)
            } else {
                format!(" [{}]", option.name)
            }
        });
    std::iter::once(name.to_owned()).chain(parameters).collect()
}

impl Commands {
    fn of(catalog: Vec<Command>, rules: Vec<Rule>, asked: &Asked, address: &str) -> Self {
        let query = asked.q.as_deref().unwrap_or_default().trim().to_owned();
        let filter = FILTERS
            .iter()
            .map(|(filter, _)| *filter)
            .find(|filter| asked.filter.as_deref() == Some(filter))
            .unwrap_or(ALL);
        let off = rules.iter().filter(|rule| !rule.enabled).count();
        let figure =
            |name: &str, count: usize| format!("{} : {}", text(name), number(count as i64));
        let figures = vec![
            figure("commands_kpi_total", catalog.len()),
            figure("commands_kpi_restrictions", rules.len() - off),
            figure("commands_kpi_disabled", off),
        ];

        let mut by_command: HashMap<String, Rule> = rules
            .into_iter()
            .map(|rule| (rule.command_name.clone(), rule))
            .collect();
        let search = query.to_lowercase();
        let mut shown: Vec<_> = catalog
            .into_iter()
            .filter(|command| {
                let rule = by_command.get(&command.name);
                let is_kept = match filter {
                    ALL => true,
                    RESTRICTED => rule.is_some_and(|rule| rule.restrictions() > 0),
                    OFF => rule.is_some_and(|rule| !rule.enabled),
                    category => command.category.as_deref() == Some(category),
                };
                is_kept && command.matches(&search)
            })
            .collect();
        shown.sort_by(|a, b| a.name.cmp(&b.name));
        let cards: Vec<_> = shown
            .iter()
            .map(|command| command.card(by_command.remove(&command.name)))
            .collect();

        // Without a filter, one click would turn the whole bot off.
        let is_filtered = !query.is_empty() || ![ALL, RESTRICTED].contains(&filter);
        let mut others: Vec<_> = by_command.into_values().collect();
        others.sort_by(|a, b| a.command_name.cmp(&b.command_name));
        Self {
            figures,
            shown: (is_filtered && !cards.is_empty()).then(|| {
                let off = cards.iter().filter(|card| !card.is_on).count();
                text_with(
                    "commands_bulk_shown",
                    &[
                        ("count", &cards.len().to_string()),
                        ("disabled", &off.to_string()),
                    ],
                )
            }),
            filters: FILTERS
                .iter()
                .map(|(name, label)| Filter {
                    label: text(label),
                    href: format!(
                        "{address}?filter={}&q={}",
                        urlencoding::encode(name),
                        urlencoding::encode(&query)
                    ),
                    active: *name == filter,
                })
                .collect(),
            filter: filter.to_owned(),
            query,
            cards,
            others,
        }
    }
}

impl Opened {
    async fn of(visit: &Visit, command: Command, mut rules: Vec<Rule>) -> Self {
        let rule = rules
            .iter()
            .position(|rule| rule.command_name == command.name)
            .map(|at| rules.remove(at));
        let (roles, channels) = tokio::join!(
            form_choices::roles(visit),
            form_choices::writable_channels(visit)
        );
        let card = command.card(rule.clone());
        let rule = rule.unwrap_or_else(|| Rule::open_to_all(&command.name));
        let saved = |ids: &[&Vec<String>]| -> Vec<Option<String>> {
            ids.iter().copied().flatten().cloned().map(Some).collect()
        };
        let saved_roles = saved(&[&rule.allowed_role_ids, &rule.blocked_role_ids]);
        let saved_channels = saved(&[&rule.allowed_channel_ids]);
        Self {
            roles: keeping(
                roles.unwrap_or_default(),
                &saved_roles.iter().collect::<Vec<_>>(),
                "@",
            ),
            channels: keeping(
                channels.unwrap_or_default(),
                &saved_channels.iter().collect::<Vec<_>>(),
                "#",
            ),
            allowed_users: rule.allowed_user_ids.join("\n"),
            blocked_users: rule.blocked_user_ids.join("\n"),
            usages: command.usages(),
            card,
            rule,
            others: rules,
        }
    }
}
