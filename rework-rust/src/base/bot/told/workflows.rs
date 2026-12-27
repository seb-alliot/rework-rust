//! The graph of a workflow, checked by the bot: its engine runs it, so it
//! alone tells what is wrong in one.
use runique::prelude::{Duration, Serialize};
use serde::de::DeserializeOwned;

/// Checking a graph reads the server on Discord.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

/// What is wrong in a graph, for the editor: `{ graph }`.
pub async fn validate<T: DeserializeOwned>(sent: &(impl Serialize + ?Sized)) -> Result<T, String> {
    super::ask("workflows/validate", sent, LONGEST_WAIT).await
}

/// Whether a graph may be saved on a server: `{ guildId, graph, actorUserId }`.
pub async fn check<T: DeserializeOwned>(sent: &(impl Serialize + ?Sized)) -> Result<T, String> {
    super::ask("workflows/check", sent, LONGEST_WAIT).await
}
