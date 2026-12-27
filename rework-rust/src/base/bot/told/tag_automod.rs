//! The rules about the tags members display: the bot's engine runs their
//! regular expressions, so it alone tells whether it can read one.
use runique::prelude::{Duration, Serialize};
use serde::de::DeserializeOwned;

const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// Whether the bot can read a regular expression: `{ pattern }`.
pub async fn check_pattern<T: DeserializeOwned>(
    sent: &(impl Serialize + ?Sized),
) -> Result<T, String> {
    super::ask("tag-automod/check-pattern", sent, LONGEST_WAIT).await
}
