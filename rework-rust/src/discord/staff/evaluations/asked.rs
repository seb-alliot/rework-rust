//! What the assistants of the MCP server ask by name: evaluating the staff, or adding the
//! note of a manager.
// Bot: write-members-new.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use discord_shared::{checks::failures::Failed, module::Request};
use guild_staff::evaluation::{
    evaluations::ShownEvaluation,
    new_evaluations::{evaluate_one, evaluate_staff, publish_note},
};

const UNREADABLE: Failed = Failed::Undelivered("demande d'évaluation illisible");

#[derive(Deserialize)]
struct ToMake {
    /// The whole staff without any.
    member: Option<String>,
    days: i64,
}

#[derive(Deserialize)]
struct ToNote {
    evaluation: String,
    note: String,
}

/// Answers with the evaluations made.
pub async fn make(request: &Request) -> Result<Value, Failed> {
    let asked = ToMake::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let made = match &asked.member {
        Some(member) => vec![evaluate_one(db, guild_id, member, asked.days).await?],
        None => evaluate_staff(db, guild_id, asked.days).await?,
    };
    let shown: Vec<ShownEvaluation> = made.iter().map(ShownEvaluation::from).collect();
    Ok(json!(shown))
}

/// Answers with the evaluation, or with nothing when there isn't such a one.
pub async fn add_note(request: &Request) -> Result<Value, Failed> {
    let asked = ToNote::deserialize(&request.body).map_err(|_| UNREADABLE)?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let noted = publish_note(db, guild_id, &asked.evaluation, Some(asked.note)).await?;
    Ok(json!(noted.as_ref().map(ShownEvaluation::from)))
}
