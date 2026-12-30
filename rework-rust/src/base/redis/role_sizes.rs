//! How many members have each role of a server: many pages show it, and Discord seldom
//! answers it.
use std::{collections::HashMap, time::Duration};

use runique::prelude::AEngine;

use crate::from_discord::FromDiscord;
use base_discord::{DiscordError, server_content::server};

/// Discord answers this one rarely: three times, then once every forty seconds.
const SIZES: FromDiscord = FromDiscord {
    fresh: Duration::from_secs(45),
    shown: Duration::from_secs(600),
};

/// How many members have each role of the server. The writes of the dashboard don't
/// empty it: there would be too many questions.
pub async fn of_server(
    engine: &AEngine,
    guild_id: &str,
) -> Result<HashMap<String, i64>, DiscordError> {
    let key = format!("discord-role-sizes:{guild_id}");
    let guild_id = guild_id.to_owned();
    let ask = move || {
        let guild_id = guild_id.clone();
        async move { server::ask_role_sizes(&guild_id).await }
    };
    SIZES.read(engine, key, ask).await
}
