//! What an administrator does to a server, from the list or from its own page. The bot
//! collects, invites and leaves.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{PATH, servers};
use administration_frame::{
    visit::Visit,
    writes::{
        Written, done_by, done_by_bot, drawn_again, part_of_address, said_by, same_in_address,
    },
};
use administration_servers::{setup, staff_servers};
use base_web::response::Failure;
use tools::{
    forms::htmx_forms::{refused, sent_field, telling_script},
    writing::translated_texts::{text, text_with},
};

/// `POST /admin/servers/staff/reconcile`
pub async fn reconcile(visit: Visit, request: Page) -> Response {
    let route = staff_servers::reconcile(visit.engine(), visit.admin());
    let done = done_by(&request, route).await;
    let written = done.map(|_| text("asrv_staff_synced"));
    shown_again(visit, &request, written).await
}

/// `POST /admin/servers/{guild_id}/invite`: `server_invite.js` opens it.
pub async fn invite(visit: Visit, request: Page) -> Response {
    let made: Result<_, Failure> = async {
        let path = bot_path(&request, "invite");
        let answer = done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await?;
        let url = answer.get("url").and_then(|url| url.as_str());
        let url = url.filter(|url| !url.is_empty()).map(str::to_string);
        url.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &text("asrv_no_invite")))
    }
    .await;
    match made {
        Ok(url) => {
            let answer = StatusCode::NO_CONTENT.into_response();
            telling_script(answer, None, "kotbo:invited", &json!({ "url": url }))
        }
        Err(failure) => refused(&request, failure, PATH).await,
    }
}

/// `POST /admin/servers/{guild_id}/rescan`
pub async fn rescan(visit: Visit, request: Page) -> Response {
    let path = bot_path(&request, "rescan-stats");
    let body = json!({ "force": false });
    let done = done_by_bot(&visit, &request, Method::POST, &path, &body).await;
    let written = done.map(|answer| said_or_done(said_by(&answer)));
    shown_again(visit, &request, written).await
}

/// `POST /admin/servers/{guild_id}/resync`
pub async fn resync(visit: Visit, request: Page) -> Response {
    let path = bot_path(&request, "resync-all");
    let done = done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await;
    let written = done.map(|answer| said_or_done(said_by(&answer)));
    shown_again(visit, &request, written).await
}

/// `POST /admin/servers/{guild_id}/template`
pub async fn reopen_template(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let server = same_in_address(&request, "guild_id")?;
        let route = setup::reopen_template(visit.engine(), visit.admin(), server);
        Ok(said_or_done(said_by(&done_by(&request, route).await?)))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/servers/{guild_id}/setup`
pub async fn skip_setup(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let server = same_in_address(&request, "guild_id")?;
        let route = setup::skip(visit.engine(), visit.admin(), server);
        Ok(said_or_done(said_by(&done_by(&request, route).await?)))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/servers/{guild_id}/leave`: the button sends the name of the server.
pub async fn leave(visit: Visit, request: Page) -> Response {
    let path = bot_path(&request, "leave");
    let done = done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await;
    let name = sent_field(&request, "name");
    let written = done.map(|_| text_with("asrv_bot_removed", &[("name", name)]));
    shown_again(visit, &request, written).await
}

/// What the answer says, when it does.
fn said_or_done(said: String) -> String {
    if said.is_empty() {
        text("asrv_action_done")
    } else {
        said
    }
}

fn bot_path(request: &Page, step: &str) -> String {
    let server = part_of_address(request, "guild_id");
    format!("/api/admin/guilds/{server}/{step}")
}

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| servers(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
