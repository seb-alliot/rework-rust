//! `/admin/support-server`: Kotbo's own server, where the bot posts its state and
//! gives a role to beta testers and to who pays, as `admin/SupportServer.svelte`.
use std::collections::HashSet;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use administration_frame::{
    console::Console,
    visit::Visit,
    writes::{Written, drawn_again},
};
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::SupportServer;
use tools::{
    forms::{
        form_choices::{Choice, with_missing_choices},
        htmx_forms::saying_failed,
    },
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/support_server.html";
const PATH: &str = "/admin/support-server";
const API: &str = "/api/admin/support-server";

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
    "admin_support_server",
    "admin_support_server_desc",
    "admin_support_unreachable",
    "d7_loading_error",
];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    /// The server just picked, whose channels and roles take the place of the others.
    guild_id: Option<String>,
}

/// What the bot answers: `/api/admin/support-server`.
#[derive(Default, Deserialize)]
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

#[derive(Default, Deserialize)]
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

pub async fn support_server(Query(asked): Query<Asked>, visit: Visit) -> Response {
    match asked.guild_id {
        Some(picked) => choices_of(picked, visit).await,
        None => saved(visit).await,
    }
}

/// `POST /admin/support-server/save`
pub async fn save(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let mut body = sent_form_values::<SupportServer>(&request).await?;
        for name in ["betaUserIds", "premiumUserIds"] {
            let pasted = body.get(name).and_then(Value::as_str);
            body[name] = json!(ids_in(pasted.unwrap_or_default()));
        }
        visit.send_to_bot(Method::PUT, API, &body).await?;
        Ok(text("admin_support_saved"))
    }
    .await;
    drawn_again(visit, &request, PATH, written, saved).await
}

/// Apart by spaces, commas or lines; a mention counts as its id.
fn ids_in(pasted: &str) -> Vec<&str> {
    let mut ids = Vec::new();
    for part in pasted.split(|sign: char| sign.is_whitespace() || ",;".contains(sign)) {
        let id = part
            .strip_prefix("<@")
            .map_or(part, |id| id.trim_start_matches('!'));
        let id = id.strip_suffix('>').unwrap_or(id);
        if !id.is_empty() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// The page whose channels and roles are those of the server `picked`: only these are
/// taken from it. Unread, they are empty.
async fn choices_of(picked: String, visit: Visit) -> Response {
    let answer = if picked.is_empty() {
        Ok(Answer::default())
    } else {
        let query = query_of(&[("guildId", &picked)]);
        visit
            .ask_bot_or_say::<Answer>(&format!("{API}{query}"))
            .await
    };
    let (mut answer, failure) = match answer {
        Ok(answer) => (answer, None),
        Err(why) => (Answer::default(), Some(why)),
    };
    answer.settings = Settings::default();
    let form = Form::of(answer, Vec::new());
    let page = shown(visit, Some(form), None).await;
    match failure {
        Some(why) => saying_failed(page, &why),
        None => page,
    }
}

async fn saved(visit: Visit) -> Response {
    let (answer, servers) = tokio::join!(
        visit.ask_bot_or_say::<Answer>(API),
        visit.ask_bot_or_say::<Servers>("/api/admin/guilds"),
    );
    let read = answer.and_then(|answer| Ok((answer, servers?.guilds)));
    let (form, failure) = match read {
        Ok((answer, servers)) => (Some(Form::of(answer, servers)), None),
        Err(why) => (None, Some(why)),
    };
    shown(visit, form, failure).await
}

async fn shown(visit: Visit, form: Option<Form>, failure: Option<String>) -> Response {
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
