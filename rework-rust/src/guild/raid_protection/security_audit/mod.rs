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
mod reading;
mod report;
mod ways_in;

use std::time::Instant;

use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::t,
};

use self::{reading::Read, report::Report};
use super::{Doing, enter};
use base::{
    bot::relay::forward_to_bot,
    common::{
        database::db::now,
        web::response::{Failure, json_error},
        writing::format::{iso_date, merged},
    },
    discord::server_content::server,
};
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

    let report = merged([
        report.scored(),
        json!({
            "stats": stats(&read),
            "generatedAt": iso_date(&now()),
            "durationMs": started_at.elapsed().as_millis() as u64,
        }),
    ]);
    Ok(Json(json!({ "report": report })).into_response())
}

/// `null` for what Discord refused to list.
fn stats(read: &Read) -> Value {
    json!({
        // As Discord counts them.
        "memberCount": read.server.member_count,
        "roleCount": read.server.roles.len(),
        "channelCount": read.server.channels.len(),
        "botCount": bots::count(read),
        "webhookCount": read.webhooks.as_ref().map(Vec::len),
        "inviteCount": read.invites.as_ref().map(Vec::len),
        "adminMemberCount": read.admins().count(),
        "nativeAutoModRules": read.rules.as_ref().map(Vec::len),
    })
}
