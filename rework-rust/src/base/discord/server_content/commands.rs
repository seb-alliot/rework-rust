//! The commands of the bot on a server: only their identifier makes them clickable.
use std::{collections::HashMap, sync::LazyLock, time::Duration};

use runique::prelude::Deserialize;

use crate::{
    DiscordError,
    requests::{api::as_bot, checked_id, recent::Recent},
};
use base_settings::SETTINGS;

/// An identifier outlives the changes of its command.
const TTL: Duration = Duration::from_secs(3600);
const STALE: Duration = Duration::from_secs(24 * 3600);

/// By server, the identifier of each command by its name.
static COMMANDS: LazyLock<Recent<HashMap<String, String>>> =
    LazyLock::new(|| Recent::new(TTL, STALE));

/// The identifier of a command the server has; `None` when it doesn't have it.
pub async fn id_of(guild_id: &str, name: &str) -> Result<Option<String>, DiscordError> {
    let commands = COMMANDS.get(guild_id, false, ask(guild_id)).await?;
    Ok(commands.get(name).cloned())
}

async fn ask(guild_id: &str) -> Result<HashMap<String, String>, DiscordError> {
    #[derive(Deserialize)]
    struct Command {
        id: String,
        name: String,
    }

    let application = &SETTINGS.discord_client_id;
    let guild_id = checked_id(guild_id)?;
    let path = format!("/applications/{application}/guilds/{guild_id}/commands");
    let commands: Vec<Command> = as_bot(&path).await?;
    let by_name = commands
        .into_iter()
        .map(|command| (command.name, command.id));
    Ok(by_name.collect())
}
