//! `POST /migration/apply` `{keys}`: writes what the staff ticked. The server is read
//! again first: what is written is what is there now, never what the page sent. What was
//! already set in Kotbo is never written over.
mod contents;
mod levels;
mod roles;
mod tickets;

use runique::prelude::{serde_json::json, *};

use crate::{
    check_admin, discord_server_not_found,
    findings::{Finding, Payload, Work},
    refused,
    scan::{plan_for, scan},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::strings_in;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    journal,
    provisioning::{UnderWay, to_the_end},
    save,
};

/// The titles of what was written, and the keys of what wasn't: there was nothing to
/// write, or it failed.
#[derive(Default)]
pub struct Done {
    pub applied: Vec<String>,
    pub skipped: Vec<String>,
}

pub async fn apply(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let keys = strings_in(&sent["keys"]).map(str::to_string).collect();
    let Done { applied, skipped } = take_over(&engine, &member, keys).await?;
    let plan = plan_for(&engine.db, &member).await?;
    let answer = json!({ "applied": applied, "skipped": skipped, "plan": plan });
    Ok(Json(answer).into_response())
}

/// Writes the findings `keys` names.
pub async fn take_over(
    engine: &AEngine,
    member: &InGuild,
    keys: Vec<String>,
) -> Result<Done, Failure> {
    check_admin(member)?;
    if keys.is_empty() {
        let why = "api.migration_nothing_picked";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let (engine, member) = (AEngine::clone(engine), member.clone());
    to_the_end(async move { run(&engine, &member, &keys).await }).await
}

async fn run(engine: &AEngine, member: &InGuild, keys: &[String]) -> Result<Done, Failure> {
    let guild_id = member.guild_id.as_str();
    // Twice at once would post two menus of roles.
    let under_way = UnderWay::start(&format!("bot-migration:{guild_id}"));
    let _under_way = under_way.ok_or_else(|| {
        let why = "api.migration_under_way";
        refused(StatusCode::CONFLICT, why)
    })?;
    let kept = server::read_again(guild_id).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let (_, findings) = scan(&engine.db, server).await?;

    let mut done = Done::default();
    for finding in findings {
        if finding.action.is_none() || !keys.contains(&finding.key) {
            continue;
        }
        let written = write(engine, member, &finding).await;
        let is_written = written.unwrap_or_else(|failure| {
            log(guild_id, &finding.key, failure);
            false
        });
        if is_written {
            done.applied.push(finding.title);
        } else {
            done.skipped.push(finding.key);
        }
    }
    forget_server_at_once(engine, guild_id).await;
    if !done.applied.is_empty() {
        let count = done.applied.len();
        let action = format!("Reprise de configuration : {count} réglage(s)");
        let details = done.applied.join(", ");
        let entry = journal::Entry {
            module: "Reprise",
            action: &action,
            details: &details,
            kind: "Settings",
            channel_id: None,
        };
        journal::note(&engine.db, member, entry).await;
    }
    Ok(done)
}

/// `false` when there was nothing left to write.
async fn write(engine: &AEngine, member: &InGuild, finding: &Finding) -> Result<bool, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    if let Some(payload) = &finding.payload {
        return match payload {
            Payload::Welcome {
                channel_id,
                message,
            } => contents::write_welcome(db, guild_id, channel_id, message).await,
            Payload::Rules {
                channel_id,
                articles,
            } => contents::write_rules(db, guild_id, channel_id, articles).await,
            Payload::TicketPanel(panel) => tickets::add_read(db, guild_id, panel).await,
            Payload::ReactionRoles {
                channel_id,
                title,
                options,
            } => roles::post_menu(engine, member, channel_id, title, options).await,
        };
    }
    match &finding.work {
        Some(Work::Setting(column, id)) => {
            let mut changes = <guild::ActiveModel as Default>::default();
            changes.set(*column, id.as_str().into());
            Ok(save(db, guild_id, changes).await?)
        }
        Some(Work::Levels(profile)) => levels::set_up(engine, guild_id, profile).await,
        Some(Work::Tickets(profile)) => tickets::add_profile(db, guild_id, profile).await,
        Some(Work::LevelRoles(found)) => levels::give_roles(db, guild_id, found).await,
        Some(Work::Staff(ladder)) => roles::make_hierarchy(engine, guild_id, ladder).await,
        Some(Work::MemberRole(id)) => roles::keep_member_role(db, guild_id, id).await,
        None => Ok(false),
    }
}

/// One that fails doesn't stop the others.
fn log(guild_id: &str, key: &str, failure: Failure) {
    match failure {
        Failure::Db(error) => {
            tracing::error!(%error, guild_id, key, "reprise impossible");
        }
        Failure::Discord(error) => {
            tracing::warn!(%error, guild_id, key, "reprise impossible");
        }
        Failure::Refused(status, said) => {
            tracing::warn!(%status, %said, guild_id, key, "reprise refusée");
        }
    }
}
