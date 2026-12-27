//! `/admin/support-server`: Kotbo's own server, where the bot posts its state and
//! gives a role to beta testers and to who pays, as `admin/SupportServer.svelte`.
use std::collections::HashSet;

use runique::prelude::*;

use administration_frame::{console::Console, visit::Visit};
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/support_server.html";
const PATH: &str = "/admin/support-server";

const TEXTS: &[&str] = &[
    "admin_support_beta",
    "admin_support_beta_desc",
    "admin_support_channel",
    "admin_support_ids",
    "admin_support_none",
    "admin_support_premium",
    "admin_support_premium_desc",
    "admin_support_premium_extra",
    "admin_support_role",
    "admin_support_save",
    "admin_support_saved",
    "admin_support_server",
    "admin_support_server_desc",
    "admin_support_unassignable",
    "admin_support_unreachable",
    "d7_loading_error",
];

/// What the bot answers: `/api/admin/support-server`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    settings: Settings,
    channels: Vec<Choice>,
    roles: Vec<Role>,
    /// The bot can't read the server picked.
    unreachable: bool,
    beta_users: Vec<Account>,
    /// `None` when the list couldn't be made.
    premium_owners: Option<Vec<Account>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    guild_id: Option<String>,
    status_channel_id: Option<String>,
    beta_role_id: Option<String>,
    beta_user_ids: Vec<String>,
    premium_role_id: Option<String>,
    premium_user_ids: Vec<String>,
}

/// A role the bot may be unable to give.
#[derive(Deserialize)]
struct Role {
    id: String,
    name: String,
    assignable: bool,
}

#[derive(Deserialize)]
struct Account {
    id: String,
    name: Option<String>,
}

/// Every server the bot is on.
#[derive(Deserialize)]
struct Servers {
    guilds: Vec<Choice>,
}

/// What `pages/administration/support_server.html` shows.
#[derive(Serialize)]
struct SupportPage {
    /// Why there is no form.
    failure: Option<String>,
    form: Option<Form>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Form {
    servers: Vec<Pick>,
    channels: Vec<Pick>,
    beta_roles: Vec<Pick>,
    premium_roles: Vec<Pick>,
    is_unreachable: bool,
    /// An id a line.
    beta_ids: String,
    premium_ids: String,
    beta_names: String,
    premium_names: String,
}

#[derive(Serialize)]
struct Pick {
    id: String,
    name: String,
    picked: bool,
    disabled: bool,
}

pub async fn support_server(visit: Visit) -> Response {
    let (answer, servers) = tokio::join!(
        visit.ask_bot_or_say::<Answer>("/api/admin/support-server"),
        visit.ask_bot_or_say::<Servers>("/api/admin/guilds"),
    );
    let read = answer.and_then(|answer| Ok((answer, servers?.guilds)));
    let (form, failure) = match read {
        Ok((answer, servers)) => (Some(Form::of(answer, servers)), None),
        Err(why) => (None, Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("admin_support_desc"));
    let page = SupportPage {
        failure,
        form,
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "support", &page).await
}

impl Form {
    fn of(answer: Answer, mut servers: Vec<Choice>) -> Self {
        servers.sort_by_cached_key(|server| server.name.to_lowercase());
        let settings = &answer.settings;
        let channels = answer
            .channels
            .into_iter()
            .map(|channel| Choice {
                name: format!("#{}", channel.name),
                ..channel
            })
            .collect();
        Self {
            servers: picks_with_saved(servers, &settings.guild_id),
            channels: picks_with_saved(channels, &settings.status_channel_id),
            beta_roles: role_picks(&answer.roles, &settings.beta_role_id),
            premium_roles: role_picks(&answer.roles, &settings.premium_role_id),
            is_unreachable: answer.unreachable,
            beta_ids: settings.beta_user_ids.join("\n"),
            premium_ids: settings.premium_user_ids.join("\n"),
            beta_names: names(&answer.beta_users),
            premium_names: match &answer.premium_owners {
                Some(owners) => {
                    let count = number(owners.len() as i64);
                    let said = text_with("admin_support_owners", &[("count", &count)]);
                    format!("{said} {}", names(owners))
                }
                None => text("admin_support_owners_unavailable"),
            },
        }
    }
}

/// `choices`, with the saved one when they lack it: saving would erase it.
fn picks_with_saved(choices: Vec<Choice>, saved: &Option<String>) -> Vec<Pick> {
    with_missing_choices(choices, &[saved], "")
        .into_iter()
        .map(|choice| Pick {
            picked: saved.as_ref() == Some(&choice.id),
            id: choice.id,
            name: choice.name,
            disabled: false,
        })
        .collect()
}

fn role_picks(roles: &[Role], saved: &Option<String>) -> Vec<Pick> {
    let out_of_reach: HashSet<&str> = roles
        .iter()
        .filter(|role| !role.assignable)
        .map(|role| role.id.as_str())
        .collect();
    let named = roles
        .iter()
        .map(|role| Choice {
            id: role.id.clone(),
            name: if role.assignable {
                role.name.clone()
            } else {
                format!("{} ({})", role.name, text("admin_support_unassignable"))
            },
        })
        .collect();
    let mut picks = picks_with_saved(named, saved);
    for pick in &mut picks {
        pick.disabled = out_of_reach.contains(&pick.id.as_str());
    }
    picks
}

fn names(accounts: &[Account]) -> String {
    let names: Vec<&str> = accounts
        .iter()
        .map(|account| account.name.as_deref().unwrap_or(&account.id))
        .collect();
    names.join(", ")
}
