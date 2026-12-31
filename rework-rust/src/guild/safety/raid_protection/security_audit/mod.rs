//! `GET /raid-protection/audit`: what is wrong in the server's protection, on
//! Discord and in the bot, with a score and what can be fixed at once.
//!
//! Every check that counts who holds a role needs all the members: they are left out when
//! there are too many, or when they aren't wanted (`deep=0`).
// Bot: securityAuditService.ts, `runSecurityAudit`.
mod bot_permissions;
mod bots;
mod discord_settings;
pub mod fixes;
mod hygiene;
mod known_members;
mod modules;
mod permissions;
mod protections;
mod reading;
mod report;
mod scoring;
mod waiting;
mod ways_in;

use std::time::Instant;

use runique::{prelude::*, translation::t};

pub use self::{
    permissions::DANGEROUS,
    report::{Category, Finding, Severity},
    scoring::Scored,
};

use self::{
    known_members::{Members, Why},
    reading::Read,
    report::Report,
};
use super::{Doing, enter};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::{Failure, answer_of};
use base_writing::format::iso_date;
use guild_core::{access::Own, language};

/// Discord gives a thousand members at a time.
const MOST_MEMBERS: i64 = 25_000;

#[derive(Deserialize)]
pub struct Asked {
    deep: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let is_deep = asked.deep.as_deref() != Some("0");
    let report = audit(db, &member.guild_id, is_deep).await?;
    Ok(answer_of("report", report.shown()))
}

/// What `/audit` shows on Discord.
pub async fn scored_on(db: &ADb, guild_id: &str) -> Result<Scored, Failure> {
    Ok(audit(db, guild_id, true).await?.report.scored())
}

/// The server looked at, and what was found.
struct Audited {
    started_at: Instant,
    read: Read,
    report: Report,
}

impl Audited {
    fn shown(self) -> AuditReport {
        AuditReport {
            scored: self.report.scored(),
            stats: stats(&self.read),
            generated_at: iso_date(&now()),
            duration_ms: self.started_at.elapsed().as_millis() as u64,
        }
    }
}

/// Looks at the server; at all its members too when it `is_deep`.
async fn audit(db: &ADb, guild_id: &str, is_deep: bool) -> Result<Audited, Failure> {
    let started_at = Instant::now();
    // As it is now: the page opens again right after a fix.
    let server = server::ask_server(guild_id).await?.ok_or_else(|| {
        let why = t("api.audit_server_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    let count = server.member_count.unwrap_or_default();
    let wanted = if !is_deep {
        Members::Bots(Why::NotAsked)
    } else if count > MOST_MEMBERS {
        Members::Bots(Why::TooMany)
    } else {
        Members::All
    };
    let read = Read::of(db, server, wanted).await?;

    let chosen = read
        .settings
        .as_ref()
        .and_then(|settings| settings.language.as_deref());
    let mut report = Report::new(language::spoken(guild_id, chosen).await);
    discord_settings::check(&read, &mut report);
    match read.known {
        Members::Bots(Why::Refused) => report.skip("skip_members"),
        Members::Bots(Why::TooMany) => {
            let (count, limit) = (count.to_string(), MOST_MEMBERS.to_string());
            let values = [("count", count.as_str()), ("limit", &limit)];
            report.skip_with("skip_members_large", &values);
        }
        Members::All | Members::Bots(Why::NotAsked) => {}
    }
    permissions::check(&read, &mut report);
    bots::check(&read, &mut report);
    ways_in::check_webhooks(&read, &mut report);
    ways_in::check_invites(&read, &mut report);
    modules::check(&read, &mut report);
    bot_permissions::check(&read, &mut report);
    hygiene::check(&read, &mut report);
    Ok(Audited {
        started_at,
        read,
        report,
    })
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
