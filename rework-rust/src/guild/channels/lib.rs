//! The channels of a server, to choose from.
pub mod bridges;
pub mod health;
pub mod management;
mod routes;
pub mod threads;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::translation::t;

use base::{
    common::web::response::{Failure, json_error},
    discord::server_content::{
        channel_lists::{categories, voice, writable},
        server,
    },
};
use guild_core::access::InGuild;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelsAnswer {
    pub text_channels: Vec<Value>,
    pub voice_channels: Vec<Value>,
    pub categories: Vec<Value>,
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
        text_channels: writable(server),
        voice_channels: voice(server),
        categories: categories(server),
    })
    .into_response())
}
