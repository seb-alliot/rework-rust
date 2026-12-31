//! The welcome, where the TypeScript bot still knows alone: who it turned away on arrival,
//! how many members there are, the drawing of the cards, and the modules not ported yet.
use runique::prelude::{Deserialize, Duration, Serialize, serde_json::json};

/// The bot waits for its own checks, a few seconds, before it answers.
const LONGEST_WAIT: Duration = Duration::from_secs(10);
/// A card may wait for the picture of the member and for its background.
const LONGEST_DRAWING: Duration = Duration::from_secs(30);

/// How many members the server has at this instant.
#[derive(Clone, Copy, Deserialize)]
pub struct Counts {
    pub members: i64,
    /// Without the bots.
    pub humans: i64,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Admitted,
    /// Kicked or banned on arrival.
    Refused,
    /// Left by themselves before the answer.
    Gone,
}

#[derive(Deserialize)]
pub struct Admission {
    pub verdict: Verdict,
    #[serde(flatten)]
    pub counts: Counts,
}

#[derive(Deserialize)]
pub struct Departure {
    /// Whether it is the bot that turned them away on arrival.
    #[serde(rename = "refused")]
    pub is_refused: bool,
    #[serde(flatten)]
    pub counts: Counts,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Card {
    Welcome,
    Leave,
    Boost,
}

/// Whether who arrives stays, once the bot has checked them. `is_checked` when they were
/// already let in: only whether they are still there is asked.
pub async fn admission(
    guild_id: &str,
    user_id: &str,
    is_checked: bool,
) -> Result<Admission, String> {
    let asked = json!({ "guildId": guild_id, "userId": user_id, "isChecked": is_checked });
    super::ask("welcome/admission", &asked, LONGEST_WAIT).await
}

pub async fn departure(guild_id: &str, user_id: &str) -> Result<Departure, String> {
    let asked = json!({ "guildId": guild_id, "userId": user_id });
    super::ask("welcome/departure", &asked, LONGEST_WAIT).await
}

pub async fn counts(guild_id: &str) -> Result<Counts, String> {
    super::ask(
        "welcome/counts",
        &json!({ "guildId": guild_id }),
        LONGEST_WAIT,
    )
    .await
}

/// The card as a PNG, drawn as the server set it.
pub async fn card(
    guild_id: &str,
    user_id: &str,
    username: &str,
    kind: Card,
) -> Result<Vec<u8>, String> {
    let asked = json!({
        "guildId": guild_id, "userId": user_id, "username": username, "kind": kind,
    });
    let drawn = super::send_to_bot_and_wait("welcome/card", &asked, LONGEST_DRAWING).await?;
    let drawn = drawn.bytes().await.map_err(|error| error.to_string())?;
    Ok(drawn.to_vec())
}

/// Gives the newcomer the clan of their other account, else one as the server set it.
pub async fn give_clan(guild_id: &str, user_id: &str) -> Result<(), String> {
    let asked = json!({ "guildId": guild_id, "userId": user_id });
    super::send_to_bot_and_wait("welcome/clan", &asked, LONGEST_DRAWING).await?;
    Ok(())
}

/// Starts the events that waited for the server to have that many members.
pub async fn check_member_count(guild_id: &str) -> Result<(), String> {
    let asked = json!({ "guildId": guild_id });
    super::send_to_bot_and_wait("welcome/member-count", &asked, LONGEST_DRAWING).await?;
    Ok(())
}
