//! `/dashboard/{guild_id}/embed-builder`, as `EmbedBuilder.svelte`: a message
//! and its embed, written beside what Discord will show of them, then sent to a
//! channel or put in place of a message the bot already sent.
//!
//! The page keeps nothing on the server: the models of a member stay in their
//! browser, and `embed_builder.js` draws the preview. The bot sends the message.
mod routes;
mod texts;
mod writes;

pub use routes::routes;
pub use writes::send_message;

use runique::prelude::serde_json::{Map, Value as Json, json};
use runique::prelude::*;

use base::discord::server_content::channel_lists as channels;
use base::{
    common::web::response::Failure,
    discord::server_content::server::{self, Server},
};
use dashboard_frame::{layout::page_frame, visit::member_visit::Visit};
use tools::{
    forms::form_choices::{self, Choice},
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

const TEMPLATE: &str = "pages/dashboard/communication/embed_builder.html";
const MESSAGE_ID: &str = "pages/dashboard/communication/_embed_message_id.html";
const PATH: &str = "/embed-builder";
const MODULE: &str = "embed_builder";
/// What Discord takes in one embed.
const MOST_FIELDS: u32 = 25;
/// The models kept in the browser.
const MOST_MODELS: u32 = 30;

/// What `pages/dashboard/communication/embed_builder.html` shows.
#[derive(Serialize)]
struct EmbedBuilderPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    address: String,
    /// The message to change: none until the member names one or sends one.
    message_id: &'static str,
    /// The models of a server are kept under its id.
    guild_id: String,
    channels: Vec<Choice>,
    /// The roles and the channels a text may mention, for the preview.
    mentioned: String,
    most_fields: u32,
    most_models: u32,
    text: Texts,
}

pub async fn embed_builder(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, server) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        server::server(visit.guild_id()),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let server = server.ok();
    let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
    let channels = server.map(channels::writable).unwrap_or_default();
    let page = EmbedBuilderPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        address: link_to(id, PATH),
        message_id: "",
        guild_id: id.to_string(),
        mentioned: mentioned(server, &channels).to_string(),
        channels: channels.iter().map(form_choices::with_sign).collect(),
        most_fields: MOST_FIELDS,
        most_models: MOST_MODELS,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "builder", &page).await)
}

fn text_of<'a>(channel: &'a Json, key: &str) -> &'a str {
    channel.get(key).and_then(Json::as_str).unwrap_or_default()
}

/// `{"roles": {id: {name, color}}, "channels": {id: name}}`; a role without a
/// color has none.
fn mentioned(server: Option<&Server>, channels: &[Json]) -> Json {
    let roles: Map<String, Json> = server
        .into_iter()
        .flat_map(|server| &server.roles)
        .map(|role| {
            let color = (role.color != 0).then(|| format!("#{:06x}", role.color));
            (
                role.id.clone(),
                json!({ "name": role.name, "color": color }),
            )
        })
        .collect();
    let channels: Map<String, Json> = channels
        .iter()
        .map(|channel| {
            (
                text_of(channel, "id").to_string(),
                text_of(channel, "name").into(),
            )
        })
        .collect();
    json!({ "roles": roles, "channels": channels })
}
