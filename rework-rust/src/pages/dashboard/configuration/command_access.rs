//! `/dashboard/{guild_id}/command-access`: who may use each of the bot's
//! commands. `?q=` and `?filter=` choose those shown, `?command=` opens one.
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*, success,
};

use crate::cache::shared_with_bot::forget_server_at_once;
use crate::common::response::Failure;
use crate::formulaires::command_access::{CommandRule, CommandSwitches};
use crate::guild::{
    economy::command_rules::Rule,
    features::sections::{self, Sections},
    journal,
};
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        htmx_forms::{is_from_htmx, refused, saved, why_refused},
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/command_access.html";
/// What the filters, the switches and the rules change, for htmx.
const PART: &str = "pages/dashboard/configuration/_command_access_content.html";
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
    "commands_saved_toast",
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

/// What `pages/dashboard/configuration/command_access.html` shows.
#[derive(Serialize)]
struct CommandAccessPage {
    may_configure: bool,
    address: String,
    /// Where the forms are sent: the page as it is shown.
    action: String,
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
    switches: CommandSwitches,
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
}

/// The command `?command=` names.
#[derive(Serialize)]
struct Opened {
    card: Card,
    rule: CommandRule,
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
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked, None).await
}

/// `POST /command-access`: the rule of the command `?command=` names, else the
/// switches of those shown.
pub async fn save_access(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (db, id) = (&engine.db, visit.guild_id());
    let rights = Sections::of(db, &visit.member, MODULE)
        .await?
        .rights(MODULE);
    if !visit.member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let count = if let Some(command) = &asked.command {
        let Some(State {
            command_catalog,
            command_restrictions,
        }) = read_state(&visit).await
        else {
            let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("common_error_occurred"));
            return Ok(refused(&request, failure, &asked.address(id)).await);
        };
        if !command_catalog.iter().any(|known| known.name == *command) {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        let rule = rule_of(command, command_restrictions);
        let form = offered(&visit, &request, &rule).await;
        match ValidationForm::try_form(form, &request).await {
            Ok(rule) => rule.write(db, id, command).await?,
            Err(form) => return show(&engine, &visit, request, &asked, Some(form)).await,
        }
    } else {
        let sent = request.form::<CommandSwitches>(CommandSwitches::NAME);
        match ValidationForm::try_form(sent, &request).await {
            Ok(switches) => switches.write(db, id).await?,
            Err(form) => {
                let failure = why_refused(form.forms());
                return Ok(refused(&request, failure, &asked.address(id)).await);
            }
        }
    };
    let details = format!("{count} règle(s) de commande enregistrée(s).");
    journal::note(
        db,
        &visit.member,
        journal::Entry {
            module: "Dashboard",
            action: "Sauvegarde restrictions commandes",
            details: &details,
            kind: "Manuel",
            channel_id: None,
        },
    )
    .await;
    forget_server_at_once(&engine, id).await;
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("commands_saved_toast"));
        return Ok(Redirect::to(&asked.address(id)).into_response());
    }
    Ok(saved(show(&engine, &visit, request, &asked, None).await?))
}

/// The page, or its part for htmx. `sent`: the rule that was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Option<CommandRule>,
) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_state::<State>(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = CommandAccessPage {
        may_configure: state.may_configure(MODULE),
        address: link_to(id, PATH),
        action: asked.address(id),
        commands: None,
        opened: None,
        text: texts(TEXTS),
    };
    if let Some(State {
        mut command_catalog,
        mut command_restrictions,
    }) = answer
    {
        command_restrictions.retain(|rule| !rule.is_blank());
        let opened = asked.command.as_ref().and_then(|name| {
            command_catalog
                .iter()
                .position(|command| command.name == *name)
        });
        if let Some(at) = opened {
            let command = command_catalog.swap_remove(at);
            let rule = rule_of(&command.name, command_restrictions);
            let form = match sent {
                Some(refused) => refused,
                None => {
                    let mut form = offered(visit, &request, &rule).await;
                    form.show(&rule);
                    form
                }
            };
            page.opened = Some(Opened {
                usages: command.usages(),
                card: command.card(Some(&rule)),
                rule: form,
            });
        } else {
            page.commands = Some(Commands::of(
                command_catalog,
                command_restrictions,
                asked,
                &page.address,
                request.form(CommandSwitches::NAME),
            ));
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(
        request,
        template,
        shell,
        "command_access",
        &page,
    ))
}

/// The rule of `command` among `rules`: open to all when it has none.
fn rule_of(command: &str, rules: Vec<Rule>) -> Rule {
    rules
        .into_iter()
        .find(|rule| rule.command_name == command)
        .unwrap_or_else(|| Rule::open(command))
}

/// The form of a command, with the roles and the channels of the server and
/// those `rule` names.
async fn offered(visit: &Visit, request: &Page, rule: &Rule) -> CommandRule {
    let (roles, channels) = tokio::join!(
        form_choices::roles(visit),
        form_choices::writable_channels(visit)
    );
    let choices = |offered: Option<Vec<Choice>>, saved: &[&Vec<String>], gone: &str| {
        let saved: Vec<_> = saved.iter().copied().flatten().cloned().map(Some).collect();
        keeping(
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

impl Asked {
    /// The page as it is shown.
    fn address(&self, guild_id: &str) -> String {
        let page = link_to(guild_id, PATH);
        let asked: Vec<_> = [
            ("command", &self.command),
            ("filter", &self.filter),
            ("q", &self.q),
        ]
        .into_iter()
        .filter_map(|(name, value)| {
            let value = value.as_deref().filter(|value| !value.is_empty())?;
            Some(format!("{name}={}", urlencoding::encode(value)))
        })
        .collect();
        if asked.is_empty() {
            page
        } else {
            format!("{page}?{}", asked.join("&"))
        }
    }
}

impl Command {
    fn card(&self, rule: Option<&Rule>) -> Card {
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
    fn of(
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
        let figure =
            |name: &str, count: usize| format!("{} : {}", text(name), number(count as i64));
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
            switches,
        }
    }
}
