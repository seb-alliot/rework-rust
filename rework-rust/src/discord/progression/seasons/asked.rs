//! What the assistants of the MCP server ask by name. Each answers with `refused`, why it
//! couldn't be done, when it couldn't.
// Bot: write-community.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base_database::whole_row::whole_row;
use base_web::response::Failure;
use discord_shared::{checks::failures::Failed, module::Request};
use guild_leveling::ranked_seasons::{
    season_closing::{close, missing_rewards::give_missing},
    season_opening::{Opening, open},
    season_planning::{create_sent, write_changes},
    seasons::erase,
};

const UNREADABLE: Failed = Failed::Undelivered("demande sur une saison illisible");

#[derive(Deserialize)]
struct Asked {
    season: String,
    /// The fields to change, under their names on the dashboard.
    #[serde(default)]
    changes: Value,
}

impl Asked {
    fn read(request: &Request) -> Result<Self, Failed> {
        Self::deserialize(&request.body).map_err(|_| UNREADABLE)
    }
}

/// The answer to what was `done`, or why it was refused.
fn answered(done: Result<Value, Failure>) -> Result<Value, Failed> {
    match done {
        Err(refusal @ Failure::Refused(..)) => Ok(refused(refusal.said().unwrap_or_default())),
        done => Ok(done?),
    }
}

fn refused(why: impl Into<String>) -> Value {
    json!({ "refused": why.into() })
}

/// Takes the season under the names of the dashboard, and answers with it.
pub async fn plan_one(request: &Request) -> Result<Value, Failed> {
    let planned = create_sent(&request.engine, &request.guild_id, &request.body).await;
    answered(planned.map(|season| json!({ "season": whole_row(&season) })))
}

pub async fn change(request: &Request) -> Result<Value, Failed> {
    let Asked { season, changes } = Asked::read(request)?;
    let changed = write_changes(&request.engine, &request.guild_id, &season, &changes).await;
    answered(changed.map(|()| json!({})))
}

pub async fn remove(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::read(request)?;
    if erase(&request.engine, &request.guild_id, &asked.season).await? {
        Ok(json!({}))
    } else {
        Ok(refused("Seule une saison à venir peut être supprimée"))
    }
}

pub async fn start(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::read(request)?;
    let opened = open(&request.engine, &request.guild_id, &asked.season).await?;
    Ok(match opened {
        Opening::Done => json!({}),
        Opening::AnotherRuns => {
            refused("Une saison est déjà en cours : termine-la avant d'en ouvrir une autre")
        }
        Opening::NotUpcoming => refused("Saison introuvable ou déjà ouverte"),
    })
}

pub async fn end(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::read(request)?;
    if close(&request.engine, &request.guild_id, &asked.season).await? {
        Ok(json!({}))
    } else {
        Ok(refused("Impossible de terminer la saison"))
    }
}

/// Answers with how many members were seen to again, and how many still miss something.
pub async fn give_again(request: &Request) -> Result<Value, Failed> {
    let asked = Asked::read(request)?;
    let given = give_missing(&request.engine, &request.guild_id, &asked.season).await;
    answered(
        given.map(|(retried, remaining)| json!({ "retried": retried, "remaining": remaining })),
    )
}
