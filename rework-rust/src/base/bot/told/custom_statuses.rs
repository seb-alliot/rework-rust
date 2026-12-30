//! What the members wrote under their name: only the TypeScript bot is told of it by
//! Discord, and keeps it.
use runique::prelude::{Deserialize, Duration, HashMap, serde_json::json, tracing};

const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// The custom status of each member the bot knows the presence of, empty for who has
/// none. `None` when the bot doesn't answer.
pub async fn custom_statuses(
    guild_id: &str,
    user_ids: &[String],
) -> Option<HashMap<String, String>> {
    #[derive(Deserialize)]
    struct Shown {
        statuses: HashMap<String, String>,
    }

    let asked = json!({ "guildId": guild_id, "userIds": user_ids });
    let answer = super::ask::<Shown, _>("members/custom-statuses", &asked, LONGEST_WAIT).await;
    match answer {
        Ok(shown) => Some(shown.statuses),
        Err(why) => {
            tracing::warn!(guild_id, why, "statuts des membres non lus");
            None
        }
    }
}
