//! The channels of a server, to choose from.
pub mod bridges;
pub mod health;
pub mod management;
mod remembered;
mod routes;
pub mod threads;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::translation::t;

use base_discord::server_content::{
    channel_lists::{Listed, category_channels, voice_channels, writable_channels},
    server,
};
use base_web::response::{Failure, json_error};
use base_writing::format::is_discord_id;
use guild_core::access::InGuild;

/// A Discord identifier; `None` for anything else.
fn discord_id(sent: Option<&Value>) -> Option<&str> {
    sent?.as_str().filter(|id| is_discord_id(id))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelsAnswer<'a> {
    pub text_channels: Vec<Listed<'a>>,
    pub voice_channels: Vec<Listed<'a>>,
    pub categories: Vec<Listed<'a>>,
}

/// `GET /channels`
pub async fn list(member: InGuild) -> Result<Response, Failure> {
    let server = server::server(&member.guild_id).await?;
    let Some(server) = &*server else {
        return Ok(json_error(
            StatusCode::NOT_FOUND,
            &t("api.discord_server_not_found"),
        ));
    };
    Ok(Json(ChannelsAnswer {
        text_channels: writable_channels(server),
        voice_channels: voice_channels(server),
        categories: category_channels(server),
    })
    .into_response())
}
