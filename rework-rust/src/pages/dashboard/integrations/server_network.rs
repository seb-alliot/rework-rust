//! `/dashboard/{guild_id}/network`: the servers that share their data under a
//! main one. The bot reads the network, for the names Discord gives, and attaches a
//! server, whose data it may merge; the rest is written here.
use runique::prelude::serde_json::{Value, json};
use runique::{axum::body::Bytes, http::request::Request as Page, prelude::*, translation::t};

use crate::{
    common::response::Failure,
    formulaires::network::{AttachedServer, NetworkName},
    guild::{
        access::Own,
        network::{founding, leaving},
    },
    pages::dashboard::{
        layout::page_frame::{self, Shell},
        shared::{
            form_choices::Choice,
            htmx_forms::{
                check_action, is_from_htmx, refused, saying, saying_also_for_information,
                why_refused,
            },
            member_visit::{Visit, render_page},
            page_links::link_to,
            refusal_texts,
            route_answers::{path_with, read_answer_or_why},
            translated_texts::{Texts, text, text_with, texts},
        },
    },
};

/// What the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_server_network_content.html";
const TEMPLATE: &str = "pages/dashboard/integrations/server_network.html";
const PATH: &str = "/network";
/// What a network holds, before the bot says it.
const USUAL_SIZE: usize = 5;
const MAIN: &str = "PRIMARY";

const TEXTS: &[&str] = &[
    "a11y_network_link_server",
    "a11y_network_name",
    "common_retry",
    "nav_network",
    "network_attach",
    "network_create",
    "network_name_ph",
    "network_pick_server",
    "network_primary_only",
];

/// `/billing/network`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    can_edit: bool,
    network: Option<Network>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Network {
    name: String,
    max_guilds: usize,
    members: Vec<Attached>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attached {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    role: String,
}

/// What `pages/dashboard/integrations/_server_network_content.html` shows.
#[derive(Serialize)]
struct NetworkPage {
    address: String,
    description: String,
    /// Why there is nothing to show: the bot keeps the network to the
    /// administrators, or doesn't answer.
    failure: Option<String>,
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    /// `None` before the server has one.
    group: Option<Group>,
}

#[derive(Serialize)]
struct Group {
    name: String,
    count: String,
    servers: Vec<Row>,
    can_edit: bool,
    /// The member's other servers; empty once the network is full.
    others: Vec<Choice>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    icon_url: Option<String>,
    role: String,
    is_main: bool,
    /// `None` when the member can't take it out.
    removal: Option<Removal>,
}

#[derive(Serialize)]
struct Removal {
    label: String,
    /// Asked first, for the server the member is on.
    question: String,
}

pub async fn network(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "network", &page))
}

/// `None` for a server the database doesn't know.
async fn load(engine: &AEngine, visit: &Visit) -> Result<Option<(Shell, NetworkPage)>, Failure> {
    let may_open = visit.member.access.can_manage_settings();
    let answer = async {
        if may_open {
            visit.ask_bot::<Answer>("/billing/network").await
        } else {
            None
        }
    };
    let (shell, answer) = tokio::join!(page_frame::load(engine, &visit.member, PATH), answer);
    let Some((shell, _)) = shell? else {
        return Ok(None);
    };
    let size = answer
        .as_ref()
        .and_then(|answer| answer.network.as_ref())
        .map_or(USUAL_SIZE, |network| network.max_guilds);
    let page = NetworkPage {
        address: link_to(visit.guild_id(), PATH),
        description: text_with("network_intro", &[("max", &size.to_string())]),
        failure: answer.is_none().then(|| {
            if may_open {
                text("network_load_failed")
            } else {
                t("api.network_admins_only").into_owned()
            }
        }),
        content: answer.map(|answer| Content {
            group: answer
                .network
                .map(|network| Group::of(network, answer.can_edit, &shell, visit.guild_id())),
        }),
        text: texts(TEXTS),
    };
    Ok(Some((shell, page)))
}

/// `POST /network`: founds the network, under the name written.
pub async fn found(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = link_to(visit.guild_id(), PATH);
    let form = request.form::<NetworkName>(NetworkName::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let body = Bytes::from(json!({ "name": form.name() }).to_string());
    let founded = founding::save(visit.engine(), Own(visit.member.clone()), body);
    if let Err(refusal) = read_answer_or_why::<Value>(founded).await {
        let failure = Failure::refused(refusal.status, &text("toast_network_create_failed"));
        return Ok(refused(&request, failure, &here).await);
    }
    done(&engine, &visit, request, &text("toast_network_saved"), None).await
}

/// What attaching a server did with its data, as the bot says it.
#[derive(Deserialize)]
struct Merge {
    moved: u64,
    combined: u64,
    kept: Vec<String>,
}

/// `POST /network/guilds`: attaches a server. Only the bot merges its data.
pub async fn attach(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = link_to(visit.guild_id(), PATH);
    let form = request.form::<AttachedServer>(AttachedServer::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let body = json!({ "targetGuildId": form.cleaned::<String>("guild_id") });
    let path = "/billing/network/guilds";
    let mut answer = match visit.send_to_bot(Method::POST, path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let failure = Failure::refused(refusal.status, &refusal_texts::why(refusal));
            return Ok(refused(&request, failure, &here).await);
        }
    };
    let merge = serde_json::from_value::<Option<Merge>>(answer["merge"].take()).unwrap_or_default();
    let said = match &merge {
        None => text("toast_network_attached"),
        Some(merge) if merge.combined == 0 => text_with(
            "toast_network_merged",
            &[("moved", &merge.moved.to_string())],
        ),
        Some(merge) => text_with(
            "toast_network_merged_combined",
            &[
                ("moved", &merge.moved.to_string()),
                ("combined", &merge.combined.to_string()),
            ],
        ),
    };
    let kept = merge.map_or(0, |merge| merge.kept.len());
    let kept = (kept > 0).then(|| text_with("toast_network_kept", &[("count", &kept.to_string())]));
    done(&engine, &visit, request, &said, kept).await
}

/// `POST /network/guilds/{target_guild_id}/remove`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("target_guild_id").unwrap_or_default();
    let removed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        leaving::remove(visit.engine(), own, path_with("target_guild_id", id)?).await
    })
    .await;
    if let Err(refusal) = removed {
        let failure = Failure::refused(refusal.status, &text("toast_network_remove_failed"));
        let here = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &here).await);
    }
    done(
        &engine,
        &visit,
        request,
        &text("toast_network_removed"),
        None,
    )
    .await
}

/// The network as it is now, for htmx; else the page. `also`: said for information,
/// beside `said`.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: &str,
    also: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        if let Some(also) = also {
            info!(request.notices => also);
        }
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    let Some((_, page)) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = saying(render_page(request, PART, None, "network", &page), said);
    Ok(match also {
        Some(also) => saying_also_for_information(part, &also),
        None => part,
    })
}

impl Group {
    fn of(network: Network, can_edit: bool, shell: &Shell, guild_id: &str) -> Self {
        let has_room = network.members.len() < network.max_guilds;
        let is_in = |id: &str| network.members.iter().any(|server| server.guild_id == id);
        Self {
            count: text_with(
                "network_count",
                &[
                    ("count", &network.members.len().to_string()),
                    ("max", &network.max_guilds.to_string()),
                ],
            ),
            others: shell
                .guilds
                .iter()
                .filter(|guild| can_edit && has_room && !is_in(&guild.id))
                .map(|guild| Choice {
                    id: guild.id.clone(),
                    name: guild.name.clone(),
                })
                .collect(),
            can_edit,
            servers: network
                .members
                .into_iter()
                .map(|server| Row::of(server, can_edit, guild_id))
                .collect(),
            name: network.name,
        }
    }
}

impl Row {
    fn of(server: Attached, can_edit: bool, guild_id: &str) -> Self {
        let is_main = server.role == MAIN;
        let is_here = server.guild_id == guild_id;
        let removal = (!is_main && (can_edit || is_here)).then(|| {
            if is_here {
                Removal {
                    label: text("network_leave"),
                    question: format!(
                        "{}\n\n{}",
                        text("network_leave_title"),
                        text("network_leave_desc")
                    ),
                }
            } else {
                Removal {
                    label: text("ba_remove"),
                    question: String::new(),
                }
            }
        });
        Self {
            id: server.guild_id,
            name: server.name,
            icon_url: server.icon_url,
            role: text(if is_main {
                "home_main_label"
            } else {
                "network_attached"
            }),
            is_main,
            removal,
        }
    }
}
