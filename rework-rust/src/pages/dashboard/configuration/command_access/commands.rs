//! The commands, and the one opened.
use runique::{http::request::Request as Page, prelude::*};

use super::{ALL, Asked, OFF, RESTRICTED};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use forms_command_access::{CommandRule, CommandSwitches};
use guild_economy::command_rules::Rule;
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    page::filter_links::FilterLink,
    writing::translated_texts::{labeled, number, text, text_with},
};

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

#[derive(Deserialize)]
pub(super) struct Command {
    pub(super) name: String,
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

#[derive(Serialize)]
pub(super) struct Commands {
    figures: Vec<String>,
    query: String,
    pub(super) filter: String,
    filters: Vec<FilterLink>,
    cards: Vec<Card>,
    /// Said above the switch of every command shown, when they are filtered.
    shown: Option<String>,
    switches: CommandSwitches,
}

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) name: String,
    description: String,
    switch_label: String,
    is_on: bool,
    restrictions: usize,
}

/// The command `?command=` names.
#[derive(Serialize)]
pub(super) struct Opened {
    pub(super) card: Card,
    pub(super) rule: CommandRule,
    pub(super) usages: Vec<Usage>,
}

/// A command as it is typed.
#[derive(Serialize)]
pub(super) struct Usage {
    typed: String,
    description: String,
}

/// The form of a command, with the roles and the channels of the server and
/// those `rule` names.
pub(super) async fn command_form(visit: &Visit, request: &Page, rule: &Rule) -> CommandRule {
    let (roles, channels) = tokio::join!(
        server_choices::roles(visit),
        server_choices::writable_channels(visit)
    );
    let choices = |offered: Option<Vec<Choice>>, saved: &[&Vec<String>], gone: &str| {
        let saved: Vec<_> = saved.iter().copied().flatten().cloned().map(Some).collect();
        with_missing_choices(
            offered.unwrap_or_default(),
            &saved.iter().collect::<Vec<_>>(),
            gone,
        )
        .into_iter()
        .map(|choice| (choice.id, choice.name))
        .collect()
    };
    let mut form = request.form::<CommandRule>(CommandRule::NAME);
    form.offer(
        choices(
            roles,
            &[&rule.allowed_role_ids, &rule.blocked_role_ids],
            "@",
        ),
        choices(channels, &[&rule.allowed_channel_ids], "#"),
    );
    form
}

impl Command {
    pub(super) fn card(&self, rule: Option<&Rule>) -> Card {
        let description = [&self.description, &self.label]
            .into_iter()
            .find(|said| !said.is_empty());
        Card {
            description: description
                .cloned()
                .unwrap_or_else(|| text("commands_no_desc")),
            switch_label: text_with("commands_toggle_aria", &[("name", &self.name)]),
            is_on: rule.is_none_or(|rule| rule.enabled),
            restrictions: rule.map_or(0, Rule::restrictions),
            name: self.name.clone(),
        }
    }

    /// `search` in lower case.
    fn matches(&self, search: &str) -> bool {
        [&self.name, &self.label, &self.description]
            .into_iter()
            .any(|said| said.to_lowercase().contains(search))
    }

    pub(super) fn usages(&self) -> Vec<Usage> {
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
    pub(super) fn of(
        catalog: Vec<Command>,
        rules: Vec<Rule>,
        asked: &Asked,
        address: &str,
        switches: CommandSwitches,
    ) -> Self {
        let query = asked.q.as_deref().unwrap_or_default().trim().to_owned();
        let filter = FILTERS
            .iter()
            .map(|(filter, _)| *filter)
            .find(|filter| asked.filter.as_deref() == Some(filter))
            .unwrap_or(ALL);
        let off = rules.iter().filter(|rule| !rule.enabled).count();
        let figure = |name: &str, count: usize| labeled(text(name), number(count as i64));
        let figures = vec![
            figure("commands_kpi_total", catalog.len()),
            figure("commands_kpi_restrictions", rules.len() - off),
            figure("commands_kpi_disabled", off),
        ];

        let by_command: HashMap<String, Rule> = rules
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
            .map(|command| command.card(by_command.get(&command.name)))
            .collect();

        // Without a filter, one click would turn the whole bot off.
        let is_filtered = !query.is_empty() || ![ALL, RESTRICTED].contains(&filter);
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
                .map(|(name, label)| FilterLink {
                    label: text(label),
                    href: format!(
                        "{address}?filter={}&q={}",
                        runique::urlencoding::encode(name),
                        runique::urlencoding::encode(&query)
                    ),
                    active: *name == filter,
                })
                .collect(),
            filter: filter.to_owned(),
            query,
            cards,
            switches,
        }
    }
}
