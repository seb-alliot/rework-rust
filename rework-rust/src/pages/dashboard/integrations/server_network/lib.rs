//! `/dashboard/{guild_id}/network`: the servers that share their data under a
//! main one. The bot attaches a server, whose data it may merge; the rest is written here.
mod deeds;
mod groups;
mod routes;
mod synced_groups;
mod teams;

use runique::{http::request::Request as Page, prelude::*, translation::t};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::{self, Shell},
    visit::member_visit::{Visit, render_page},
};
use deeds::{attach, create_network, remove, sync_group};
use groups::{Answer, Content, Group, USUAL_SIZE};
use guild_core::{network::reading, user::views::Reachable};
use teams::{change_grade, network_team};
use tools::{
    answers::route_answers::read_answer,
    forms::{
        form_choices::Choice,
        htmx_forms::{is_from_htmx, saying_also_for_information, with_failure_message},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;

/// What the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_server_network_content.html";

const TEMPLATE: &str = "pages/dashboard/integrations/server_network.html";

const PATH: &str = "/network";

const TEXTS: &[&str] = &[
    "a11y_network_link_server",
    "a11y_network_name",
    "common_retry",
    "nav_network",
    "network_attach",
    "network_create",
    "network_grade_saved",
    "network_name_ph",
    "network_pick_server",
    "network_primary_only",
    "network_sync_cancel",
    "network_sync_desc",
    "network_sync_fresh",
    "network_sync_merge",
    "network_sync_title",
    "network_team_empty",
    "common_loading",
];

/// What `pages/dashboard/integrations/_server_network_content.html` shows.
#[derive(Serialize)]
struct NetworkPage {
    address: String,
    description: String,
    /// Why there is nothing to show: the network is kept to the administrators, or
    /// couldn't be read.
    failure: Option<String>,
    content: Option<Content>,
    text: &'static Texts,
}

pub async fn network(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "network",
        &page,
    ))
}

/// The servers the member opens, with what is around the page for a browser: htmx does
/// without.
async fn read_servers(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, Vec<Choice>)>, Failure> {
    if is_from_htmx(headers) {
        let (db, session) = (&engine.db, &visit.member.session);
        let reachable = Reachable::ask(db, session, false).await?;
        let guilds = reachable.open_guilds(db, session).await?.into_iter();
        let opened = guilds.map(|guild| Choice {
            id: guild.id.to_string(),
            name: guild.name.to_string(),
        });
        return Ok(Some((None, opened.collect())));
    }
    let shell = page_frame::load(engine, &visit.member, PATH).await?;
    Ok(shell.map(|(shell, _)| {
        let opened = shell.guilds.iter().map(|guild| Choice {
            id: guild.id.clone(),
            name: guild.name.clone(),
        });
        let opened = opened.collect();
        (Some(shell), opened)
    }))
}

/// `None` for a server the database doesn't know; no shell for htmx.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    headers: &HeaderMap,
) -> Result<Option<(Option<Shell>, NetworkPage)>, Failure> {
    let may_open = visit.member.access.can_manage_settings();
    let answer = async {
        if may_open {
            read_answer::<Answer>(reading::read(visit.engine(), visit.member.clone())).await
        } else {
            None
        }
    };
    let (servers, answer) = tokio::join!(read_servers(engine, visit, headers), answer);
    let Some((shell, opened)) = servers? else {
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
                .map(|network| Group::of(network, answer.can_edit, opened, visit.guild_id())),
        }),
        text: kept_texts(TEXTS),
    };
    Ok(Some((shell, page)))
}

/// The network as it is now, for htmx; else the page. `also`: said for information,
/// beside `said`.
async fn show_page_again(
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
    let Some((_, page)) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = with_failure_message(render_page(request, PART, None, "network", &page), said);
    Ok(match also {
        Some(also) => saying_also_for_information(part, &also),
        None => part,
    })
}
