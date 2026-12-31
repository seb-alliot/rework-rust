//! What the assistants of the MCP server ask by name.
// Bot: write-community.ts, read-analytics.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use discord_shared::{checks::failures::Failed, module::Request};
use entities_channels::channel_health_alert::ChannelHealthAlertStatus as Status;
use guild_channels::health::{
    alerts::settle,
    channel_analysis::{Analysis, judge},
    channel_health::{Changes, settings_as_json, write},
    moved_channels::{put_away, split},
};

const UNREADABLE: Failed = Failed::Undelivered("demande sur la santé des salons illisible");

#[derive(Deserialize)]
struct ToSettle {
    alert: String,
    is_applied: bool,
    note: Option<String>,
}

#[derive(Deserialize)]
struct Asked {
    channel: String,
}

/// Answers with the channels judged, or with nothing when there is nothing to judge.
pub async fn analyse(request: &Request) -> Result<Value, Failed> {
    let judged = judge(&request.engine.db, &request.guild_id).await?;
    Ok(json!(judged.as_ref().map(Analysis::shown)))
}

/// Takes the settings under their names on the dashboard, and answers with all of them.
pub async fn configure(request: &Request) -> Result<Value, Failed> {
    let changes = Changes::sent(&request.body, None).ok_or(UNREADABLE)?;
    let saved = write(&request.engine, &request.guild_id, changes).await?;
    Ok(json!(settings_as_json(&saved)))
}

/// Writes that an alert was followed or left aside, without touching the channel; answers
/// with whether there is such an alert.
pub async fn settle_alert(request: &Request) -> Result<Value, Failed> {
    /// Who the alerts say it was.
    const ASSISTANT: &str = "mcp_agent";

    let asked = ToSettle::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let status = if asked.is_applied {
        Status::Applied
    } else {
        Status::Dismissed
    };
    let (engine, guild_id) = (&request.engine, &request.guild_id);
    let note = asked.note.as_deref();
    let is_known = settle(engine, guild_id, &asked.alert, status, ASSISTANT, note).await?;
    Ok(json!(is_known))
}

/// Answers with the channel created, or with nothing when it couldn't be.
pub async fn split_channel(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let created = split(&request.engine, &request.guild_id, &asked.channel).await;
    Ok(json!(created.ok()))
}

/// Answers with whether the channel is archived.
pub async fn archive(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let archived = put_away(&request.engine, &request.guild_id, &asked.channel).await;
    Ok(json!(archived.is_ok()))
}
