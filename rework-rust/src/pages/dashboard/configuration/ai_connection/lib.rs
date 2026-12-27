//! `/dashboard/{guild_id}/mcp-settings`, as `MCPSettings.svelte`: the keys an AI
//! assistant reads and acts on this server with, how to plug each assistant in,
//! the REST address, the widget to embed, and what the MCP server last saw
//! (`?logs=1`). The dialogs are in the address too: `?new=1`.
mod assistants;
mod editor;
mod keys;
mod page_content;
mod routes;
mod server_tone;
mod texts;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use assistants::{DirectLink, direct_link};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use guild_core::access::Own;
use guild_mcp_keys::{self as mcp_keys, formulaires::NewKey};
use page_content::show;
use tools::{
    answers::route_answers::{path_with, read_long_answer_or_say},
    forms::htmx_forms::{check_action, is_from_htmx, refused, saved_form},
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::text},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/ai_connection.html";

/// What htmx swaps: the keys, the dialog that is open, and the link of a key.
const KEYS_PART: &str = "pages/dashboard/configuration/_ai_connection_keys.html";

const DIALOG_PART: &str = "pages/dashboard/configuration/_ai_connection_dialog.html";

const DIRECT_PART: &str = "pages/dashboard/configuration/_ai_connection_direct_link.html";

const PATH: &str = "/mcp-settings";

// ── What the routes and the bot answer ────────────────────────────────────────────────────

/// A key just made: `secret` is never given again.
#[derive(Deserialize, Serialize)]
struct Made {
    id: String,
    #[serde(rename(deserialize = "fullKey"))]
    secret: String,
    #[serde(skip_deserializing)]
    direct_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DirectAnswer {
    direct_url: String,
    expires_at: DateTime<Utc>,
}

/// What became of the form of a new key.
#[derive(Default)]
struct Sent {
    refused: Option<NewKey>,
    made: Option<Made>,
}

// ── What the page shows ─────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
pub struct Asked {
    logs: Option<String>,
    new: Option<String>,
    /// The key to make a direct link of.
    direct: Option<String>,
}

#[derive(Serialize)]
struct MadeLink {
    url: String,
    expires: String,
}

pub async fn mcp_settings(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let direct = asked.direct.as_deref();
    let Some(key_id) = direct.filter(|_| is_from_htmx(&request.headers)) else {
        return show(&engine, &visit, request, &asked, Sent::default()).await;
    };
    let link = direct_link(&engine, &visit, &request.headers, key_id).await;
    let Some(link) = link else {
        let why = text("mcp_toast_err_direct_url");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let key = DirectLink {
        link,
        text: kept_texts(texts::TEXTS),
    };
    Ok(render_page(request, DIRECT_PART, None, "direct", &key))
}

/// `POST /mcp-settings`: the key is shown once, in the answer.
pub async fn make_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    if let Err(failure) = mcp_keys::may_make(&engine.db, &visit.member).await {
        return Ok(refused(&request, failure, &address_of(&visit)).await);
    }
    let asked = Asked {
        new: Some(String::new()),
        ..Asked::default()
    };
    let sent = request.form::<NewKey>(NewKey::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let sent = Sent {
                refused: Some(form),
                made: None,
            };
            return show(&engine, &visit, request, &asked, sent).await;
        }
    };
    let made = read_long_answer_or_say::<Made>(mcp_keys::create(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(form.body()),
    ))
    .await;
    let sent = match made {
        Ok(mut made) => {
            made.direct_url = direct_link(&engine, &visit, &request.headers, &made.id)
                .await
                .map(|link| link.url);
            Sent {
                made: Some(made),
                refused: None,
            }
        }
        Err(why) => {
            form.forms_mut().errors.push(why);
            Sent {
                refused: Some(form),
                made: None,
            }
        }
    };
    show(&engine, &visit, request, &asked, sent).await
}

/// `POST /mcp-settings/keys/{key_id}/delete`.
pub async fn delete_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let address = address_of(&visit);
    let id = request.get_path("key_id").unwrap_or_default();
    let removed = read_long_answer_or_say::<Value>(mcp_keys::turn_off(
        visit.engine(),
        Own(visit.member.clone()),
        path_with("key_id", id)?,
    ))
    .await;
    if let Err(why) = removed {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return Ok(refused(&request, failure, &address).await);
    }
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("mcp_toast_key_revoked"));
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(&engine, &visit, request, &Asked::default(), Sent::default()).await?;
    Ok(saved_form(part))
}

fn address_of(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}
