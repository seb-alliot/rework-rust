//! What the assistants of the MCP server ask by name: declaring an absence, deciding of one,
//! or erasing it.
// Bot: write-staff-leadership.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base_writing::sent_values::date_in;
use discord_shared::{checks::failures::Failed, module::Request};
use entities_team::staff_absence::AbsenceStatus;
use guild_absences::{
    BAD_RECIPIENT, Changed, Decision, Declaration, change, declare, erase, tell_away,
};
use guild_core::{language, staff_rows::Absence};
use guild_staff_file::{Team, line_of};

/// Whom the decision is said to come from.
const ASSISTANT: &str = "mcp_agent";

#[derive(Deserialize)]
struct ToDeclare {
    away: String,
    superior: String,
    kind: String,
    reason: String,
    message: Option<String>,
    start: String,
    end: Option<String>,
    #[serde(default)]
    notifies_on_mention: bool,
}

#[derive(Deserialize)]
struct ToDecide {
    absence: String,
    status: String,
    note: Option<String>,
}

#[derive(Deserialize)]
struct ToErase {
    absence: String,
}

const UNREADABLE: Failed = Failed::Undelivered("demande d'absence illisible");

/// Answers with the absence, or with `refused`: why it can't be.
pub async fn declare_one(request: &Request) -> Result<Value, Failed> {
    let asked = ToDeclare::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let starts_at = date_in(&asked.start).ok_or(UNREADABLE)?;
    let ends_at = match &asked.end {
        Some(end) => Some(date_in(end).ok_or(UNREADABLE)?),
        None => None,
    };
    let team = Team::of(&request.engine, guild_id).await;
    let (away, superior) =
        tokio::try_join!(line_of(&team, &asked.away), line_of(&team, &asked.superior))?;
    let declaration = Declaration {
        away: &away.ok_or(UNREADABLE)?,
        superior: superior.as_ref(),
        superior_id: &asked.superior,
        kind: &asked.kind,
        reason: &asked.reason,
        message: asked.message.as_deref(),
        starts_at,
        ends_at,
        notifies_on_mention: asked.notifies_on_mention,
    };
    match declare(&request.engine, guild_id, declaration).await? {
        Some(declared) => Ok(json!({ "absence": Absence::from(&declared) })),
        None => {
            let lang = language::spoken_on(db, guild_id).await;
            Ok(json!({ "refused": lang.get(BAD_RECIPIENT) }))
        }
    }
}

/// Answers with the absence, or with nothing when there isn't such a one.
pub async fn decide(request: &Request) -> Result<Value, Failed> {
    let asked = ToDecide::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let status: AbsenceStatus = asked.status.parse().map_err(|_| UNREADABLE)?;
    let decision = Decision {
        status,
        by: ASSISTANT,
        note: asked.note.as_deref(),
    };
    let (engine, guild_id) = (&request.engine, request.guild_id.as_str());
    let changed = change(engine, guild_id, &asked.absence, &decision, |_| true).await?;
    let Changed::Now(decided, away) = changed else {
        return Ok(Value::Null);
    };
    tell_away(&engine.db, guild_id, &decided, away.as_deref(), ASSISTANT).await;
    Ok(json!(Absence::from(&*decided)))
}

/// Answers whether there was such an absence.
pub async fn remove(request: &Request) -> Result<Value, Failed> {
    let asked = ToErase::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let erased = erase(&request.engine, &request.guild_id, &asked.absence).await?;
    Ok(json!(erased))
}
