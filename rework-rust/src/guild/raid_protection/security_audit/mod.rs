//! `GET /raid-protection/audit`: what is wrong in the server's protection, on
//! Discord and in the bot, with a score and what can be fixed at once.
//!
//! Every check that counts who holds a role needs all the members. The bot
//! answers when they can't be read here, are too many, or aren't wanted
//! (`deep=0`): it holds some of them in memory.
mod bot_permissions;
mod bots;
mod discord_settings;
mod hygiene;
mod modules;
mod permissions;
mod protections;
mod reading;
mod report;
mod scoring;
mod waiting;
mod ways_in;

use std::time::Instant;

use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
};

use self::{reading::Read, report::Report, scoring::Scored};
use super::{Doing, answer_of, enter};
use base_bot::relay::forward_to_bot;
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::{Failure, json_error};
use base_writing::format::iso_date;
use guild_core::{access::Own, language};

/// Discord gives a thousand members at a time and slows down past ten answers
/// in ten seconds: past this many, the bot is faster.
const MOST_MEMBERS: i64 = 5_000;

#[derive(Deserialize)]
pub struct Asked {
    deep: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let started_at = Instant::now();
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    if asked.deep.as_deref() == Some("0") {
        return Ok(forward_to_bot(request).await);
    }

    // As it is now: the page opens again right after a fix.
    let server = match server::ask_server(&member.guild_id).await {
        Ok(Some(server)) => server,
        Ok(None) => {
            return Ok(json_error(
                StatusCode::NOT_FOUND,
                &t("api.audit_server_not_found"),
            ));
        }
        Err(_) => return Ok(forward_to_bot(request).await),
    };
    if server.member_count.is_none_or(|count| count > MOST_MEMBERS) {
        return Ok(forward_to_bot(request).await);
    }
    let Some(read) = Read::of(db, server).await? else {
        return Ok(forward_to_bot(request).await);
    };

    let chosen = read
        .settings
        .as_ref()
        .and_then(|settings| settings.language.as_deref());
    let mut report = Report::new(language::spoken(&member.guild_id, chosen).await);
    discord_settings::check(&read, &mut report);
    permissions::check(&read, &mut report);
    bots::check(&read, &mut report);
    ways_in::check_webhooks(&read, &mut report);
    ways_in::check_invites(&read, &mut report);
    modules::check(&read, &mut report);
    bot_permissions::check(&read, &mut report);
    hygiene::check(&read, &mut report);

    let report = AuditReport {
        scored: report.scored(),
        stats: stats(&read),
        generated_at: iso_date(&now()),
        duration_ms: started_at.elapsed().as_millis() as u64,
    };
    Ok(answer_of("report", report))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuditReport {
    #[serde(flatten)]
    scored: Scored,
    stats: Stats,
    generated_at: String,
    duration_ms: u64,
}

/// `null` for what Discord refused to list.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    /// As Discord counts them.
    member_count: Option<i64>,
    role_count: usize,
    channel_count: usize,
    bot_count: usize,
    webhook_count: Option<usize>,
    invite_count: Option<usize>,
    admin_member_count: usize,
    native_auto_mod_rules: Option<usize>,
}

fn stats(read: &Read) -> Stats {
    Stats {
        member_count: read.server.member_count,
        role_count: read.server.roles.len(),
        channel_count: read.server.channels.len(),
        bot_count: bots::count(read),
        webhook_count: read.webhooks.as_ref().map(Vec::len),
        invite_count: read.invites.as_ref().map(Vec::len),
        admin_member_count: read.admins().count(),
        native_auto_mod_rules: read.rules.as_ref().map(Vec::len),
    }
}
