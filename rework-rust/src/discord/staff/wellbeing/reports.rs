//! What a member reports to the cell, and the code that lets them follow it. The database
//! keeps the digest of the code alone: nothing there links a code to someone.
// Bot: wellbeingReport.ts, wellbeingReportPolicy.ts.
use base_security::crypto::{random_bytes, sha256_hex};
use base_web::limits::rate_limiter;
use base_writing::sent_values::cut_text;
use discord_shared::checks::failures::Failed;
use entities_support::{wellbeing_case as case, wellbeing_reporter_message as message};
use guild_wellbeing::{
    alerts::{self, Alert, REPORT},
    cases::{Author, add_events_by, mark_case_active},
    formulaires::ReporterReply,
    readable_text, sealed,
};
use runique::{prelude::*, sea_orm::TransactionTrait};

use crate::config_of;

pub const LONGEST_REPORT: u16 = 2000;
const CLOSED: &str = "CLOSED";
const ANONYMOUS_ID: &str = "ANONYMOUS";
const ANONYMOUS: Author<'_> = Author {
    id: None,
    name: "Anonyme",
};
/// Neither I, O, 0 nor 1: a code copied by hand isn't mistaken.
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// How many messages the reporter may write on a case.
const MOST_MESSAGES: usize = 20;
/// The last exchanges they are shown.
const SHOWN: usize = 5;

/// One report every ten minutes: the cell isn't drowned.
static REPORTS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 10 * 60));
/// One code tried every ten seconds: guessing one stays out of reach.
static CODES: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1, 10));

pub struct Reporter<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub is_anonymous: bool,
}

pub enum Reported {
    /// With the code, given once only.
    Sent {
        code: String,
    },
    Closed,
    TooSoon,
    Empty,
}

/// Opens a case with what the member writes, and warns the cell.
pub async fn submit(
    db: &ADb,
    guild_id: &str,
    reporter: &Reporter<'_>,
    written: &str,
) -> Result<Reported, Failed> {
    let summary = cut_text(written.trim(), usize::from(LONGEST_REPORT));
    if summary.is_empty() {
        return Ok(Reported::Empty);
    }
    let config = config_of(db, guild_id).await?;
    let Some(config) = config.filter(|config| config.enabled && config.report_enabled) else {
        return Ok(Reported::Closed);
    };
    if !REPORTS.is_allowed(&format!("{guild_id}:{}", reporter.id)) {
        return Ok(Reported::TooSoon);
    }

    let author = if reporter.is_anonymous {
        ANONYMOUS
    } else {
        Author {
            id: Some(reporter.id),
            name: reporter.name,
        }
    };
    let code = new_code().ok_or(Failed::Undelivered("aucun code de suivi tiré"))?;
    let transaction = db.begin().await?;
    let opened = case::ActiveModel {
        guild_id: Set(guild_id.to_owned()),
        tracking_code_hash: Set(Some(digest(guild_id, &code))),
        subject_user_id: Set(author.id.map(str::to_owned)),
        title: Set(sealed("Signalement depuis Discord", guild_id)?),
        subject_name: Set(sealed(author.name, guild_id)?),
        summary: Set(sealed(summary, guild_id)?),
        category: Set("SIGNALEMENT".to_owned()),
        severity: Set("NORMAL".to_owned()),
        source: Set("DISCORD".to_owned()),
        created_by_id: Set(author.id.unwrap_or(ANONYMOUS_ID).to_owned()),
        created_by_name: Set(author.name.to_owned()),
        ..Default::default()
    };
    let opened = opened.insert(&transaction).await?;
    let done = [("CREATED", Some("DISCORD"))];
    add_events_by(&transaction, author, &opened.id, &done).await?;
    transaction.commit().await?;

    let text = match author.id {
        Some(id) => alerts::text_of("alert_report_named", &[("actor", &alerts::mention(id))]),
        None => alerts::text_of("alert_report_anonymous", &[]),
    };
    let alert = Alert {
        event: REPORT,
        actor_id: author.id.unwrap_or_default(),
        text,
        also_told: Vec::new(),
    };
    alerts::send(db, &config, alert);
    Ok(Reported::Sent { code })
}

/// Two groups of five letters.
fn new_code() -> Option<String> {
    let drawn = random_bytes::<10>()?;
    let letters = drawn.map(|byte| char::from(LETTERS[usize::from(byte) % LETTERS.len()]));
    let (start, end) = letters.split_at(5);
    let (start, end): (String, String) = (start.iter().collect(), end.iter().collect());
    Some(format!("{start}-{end}"))
}

/// Bound to the server, however the code was typed.
fn digest(guild_id: &str, code: &str) -> String {
    let typed = code.chars().flat_map(char::to_uppercase);
    let code: String = typed
        .filter(|letter| !letter.is_whitespace() && *letter != '-')
        .collect();
    sha256_hex(&format!("{guild_id}:{code}"))
}

/// One message between the reporter and the cell.
pub struct Exchanged {
    pub is_from_reporter: bool,
    pub text: String,
}

pub enum Found {
    TooSoon,
    Unknown,
    Report {
        /// `received`, `in_progress` or `closed`: never who follows it.
        state: &'static str,
        thread: Vec<Exchanged>,
    },
}

/// Where the report of this code is, and its last exchanges.
pub async fn look_up(db: &ADb, guild_id: &str, user_id: &str, code: &str) -> Result<Found, Failed> {
    if !CODES.is_allowed(&format!("track:{guild_id}:{user_id}")) {
        return Ok(Found::TooSoon);
    }
    let Some(report) = report_of(db, guild_id, code).await? else {
        return Ok(Found::Unknown);
    };
    if report.deleted_at.is_some() {
        return Ok(Found::Report {
            state: "closed",
            thread: Vec::new(),
        });
    }
    let last = search!(message::Entity => CaseId eq report.id.as_str(), desc CreatedAt)
        .limit(SHOWN as u64)
        .all(db)
        .await?;
    let shown = last.iter().rev().map(|message| Exchanged {
        is_from_reporter: message.from_reporter,
        text: readable_text(&message.content, guild_id),
    });
    let is_followed = report.assignee_id.is_some_and(|id| !id.is_empty());
    let state = match report.status.as_str() {
        CLOSED => "closed",
        "MONITORING" => "in_progress",
        _ if is_followed => "in_progress",
        _ => "received",
    };
    Ok(Found::Report {
        state,
        thread: shown.collect(),
    })
}

async fn report_of(db: &ADb, guild_id: &str, code: &str) -> Result<Option<case::Model>, DbErr> {
    search!(case::Entity =>
        TrackingCodeHash eq digest(guild_id, code), GuildId eq guild_id)
    .first(db)
    .await
}

pub enum Answered {
    Sent,
    TooSoon,
    Unknown,
    Closed,
    Empty,
}

/// Writes to the cell on the report of this code. Nothing links the message to its author.
pub async fn write_back(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    code: &str,
    written: &str,
) -> Result<Answered, Failed> {
    let content = ReporterReply::content_in(written.trim());
    if content.is_empty() {
        return Ok(Answered::Empty);
    }
    if !CODES.is_allowed(&format!("reply:{guild_id}:{user_id}")) {
        return Ok(Answered::TooSoon);
    }
    let Some(report) = report_of(db, guild_id, code).await? else {
        return Ok(Answered::Unknown);
    };
    let config = config_of(db, guild_id).await?;
    let sent = search!(message::Entity => CaseId eq report.id.as_str(), FromReporter eq true)
        .count(db)
        .await?;
    let is_open = report.status != CLOSED
        && report.deleted_at.is_none()
        && usize::try_from(sent).is_ok_and(|sent| sent < MOST_MESSAGES);
    let Some(config) = config.filter(|config| config.enabled && is_open) else {
        return Ok(Answered::Closed);
    };

    let transaction = db.begin().await?;
    // First: it holds the case until its history is written.
    mark_case_active(&transaction, &report.id).await?;
    let written = message::ActiveModel {
        case_id: Set(report.id.clone()),
        from_reporter: Set(true),
        content: Set(sealed(content, guild_id)?),
        ..Default::default()
    };
    written.insert(&transaction).await?;
    let done = [("REPORTER_MESSAGE", None)];
    add_events_by(&transaction, ANONYMOUS, &report.id, &done).await?;
    transaction.commit().await?;

    let alert = Alert {
        event: REPORT,
        actor_id: "",
        text: alerts::text_of("alert_report_follow_up", &[]),
        also_told: report.assignee_id.into_iter().collect(),
    };
    alerts::send(db, &config, alert);
    Ok(Answered::Sent)
}
