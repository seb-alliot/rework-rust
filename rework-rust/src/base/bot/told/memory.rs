//! What the bot holds in its own memory about a server, beside what it keeps
//! in Redis.
use runique::prelude::{Duration, Serialize};

/// How long the bot is given to forget: the write that asks for it is done.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Forgotten<'a> {
    guild_id: &'a str,
}

/// Makes the bot forget what it remembers of the server: it reads it again.
pub async fn forget_server(guild_id: &str) -> Result<(), String> {
    let server = Forgotten { guild_id };
    super::send_to_bot_and_wait("guild-cache/forget", &server, LONGEST_WAIT)
        .await
        .map(|_| ())
}
