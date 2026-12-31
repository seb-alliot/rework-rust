//! What the assistants of the MCP server ask by name: linking two accounts, or separating
//! them.
// Bot: write-members-alt-accounts.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use discord_shared::{checks::failures::Failed, module::Request};
use entities_sanctions::linked_account::LinkedAccountType;
use guild_members::double_accounts::{Linking, Pair, link_by_hand, said_by_hand, unlink_by_hand};

/// Whom the link is said to come from.
const ASSISTANT: &str = "mcp_agent";

#[derive(Deserialize)]
struct Asked {
    first: String,
    second: String,
    #[serde(default)]
    reason: String,
    /// The key the assistant used.
    by: Option<String>,
}

fn read(request: &Request) -> Result<(Asked, Pair), Failed> {
    let unreadable = Failed::Undelivered("comptes à lier illisibles");
    let Ok(asked) = Asked::deserialize(&request.body) else {
        return Err(unreadable);
    };
    match Pair::of(&asked.first, &asked.second) {
        Some(pair) => Ok((asked, pair)),
        None => Err(unreadable),
    }
}

/// Answers with the identifier of the link.
pub async fn link(request: &Request) -> Result<Value, Failed> {
    let (asked, pair) = read(request)?;
    let linking = Linking {
        pair: &pair,
        kind: LinkedAccountType::Manual,
        reason: &asked.reason,
        metadata: Some(said_by_hand(asked.by.as_deref().unwrap_or(ASSISTANT))),
    };
    let link = link_by_hand(&request.engine, &request.guild_id, ASSISTANT, linking).await?;
    Ok(json!(link.id))
}

/// Answers whether they were linked.
pub async fn unlink(request: &Request) -> Result<Value, Failed> {
    let (_, pair) = read(request)?;
    let were_linked = unlink_by_hand(&request.engine, &request.guild_id, &pair).await?;
    Ok(json!(were_linked))
}
