//! `/dashboard/{guild_id}/command-access`: who may use each of the bot's
//! commands. `?q=` and `?filter=` choose those shown, `?command=` opens one.
mod commands;
mod routes;
mod saving;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use commands::{Command, Commands, Opened, command_form};
use formulaires::command_access::{CommandRule, CommandSwitches};
use guild_economy::command_rules::Rule;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_state,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts},
    },
};
use saving::{rule_of, save_access};

pub use routes::routes;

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

pub async fn command_access(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked, None).await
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
                    let mut form = command_form(visit, &request, &rule).await;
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
