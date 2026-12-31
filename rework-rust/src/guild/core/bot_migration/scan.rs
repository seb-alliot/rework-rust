//! `GET /migration`: the bots of the server, what was found of their work, and what is
//! left to do by hand.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::{
    Site,
    bots::{self, DetectedBot},
    findings::{Finding, by_name, of_bots, roles},
    manual_steps, messages, server_for,
};
use base_discord::server_content::server::{self, Server};
use base_web::response::Failure;
use guild_core::access::InGuild;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let plan = plan_for(&engine.db, &member).await?;
    Ok(Json(plan).into_response())
}

/// The answer of [`read`], for the pages.
pub async fn plan_for(db: &ADb, member: &InGuild) -> Result<Value, Failure> {
    let kept = server_for(member).await?;
    let server = (*kept)
        .as_ref()
        .ok_or_else(crate::discord_server_not_found)?;
    let (bots, findings) = scan(db, server).await?;
    let left = manual_steps::left(&bots, &findings);
    Ok(json!({ "bots": bots, "findings": findings, "manualSteps": left }))
}

/// The bots of the server, and what was found there, in the order it is shown.
pub(crate) async fn scan(
    db: &ADb,
    server: &Server,
) -> Result<(Vec<DetectedBot>, Vec<Finding>), Failure> {
    let guild_id = server.id();
    let own_id = server::bot_id().await?;
    // Asked together: each answer takes as long as the others to come back from Discord.
    let (members, named, in_messages) = tokio::join!(
        server::all_members(guild_id),
        by_name::find(server),
        messages::find(db, server, &own_id, by_name::to_read(server)),
    );
    let members = match members {
        Ok(members) => members,
        // The channels and the roles still say something.
        Err(error) => {
            tracing::warn!(%error, guild_id, "membres du serveur illisibles");
            Arc::new(Vec::new())
        }
    };
    let site = Site {
        server,
        members: &members,
        own_id: &own_id,
    };
    let bots = bots::detected(site);
    let mut findings = of_bots::find(&bots);
    findings.extend(named);
    findings.extend(in_messages);
    findings.extend(roles::find(db, site).await?);
    Ok((bots, findings))
}
