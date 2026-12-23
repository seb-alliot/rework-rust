//! `GET /api/dashboard/guilds/{guild_id}/home-tasks`: what waits for the
//! staff. Each subject is a queue (tickets, appeals…) or a fault of the
//! settings (a permission the bot lacks, a channel deleted since).
//!
//! What everybody shares is kept for the server, once per language as it holds
//! texts; what belongs to the reader is kept for them alone. Any write of the
//! dashboard empties both. Rights are applied after: a module turned off gives nothing,
//! and a reader only finds the sections open to them.
mod faults;
mod queues;
mod reader;

use std::cmp::Reverse;

use runique::prelude::serde_json::{self, json};
use runique::{prelude::*, translation::current_lang, utils::aliases::ADb};

use crate::{
    cache::shared_with_bot::{keep, kept},
    common::{db::now, format::iso_date, response::Failure, sent_values},
    guild::{access::InGuild, features::sections::Sections, network::data_server, setup::Progress},
};

const KEPT_SECONDS: u64 = 30;
/// The rows named under a subject.
const PREVIEWS: usize = 3;
/// The longest a title is shown.
const LONGEST_TITLE: usize = 60;

/// From the most pressing to the least.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Critical,
    Warning,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Subject {
    BotPermissions,
    BrokenReferences,
    TicketsPendingValidation,
    TicketsUnclaimed,
    BanAppealsPending,
    SanctionReportsMissing,
    AdminRequestsPending,
    AltDetections,
    AltLinksPending,
    AbsencesPending,
    StaffTasksMine,
    PollsUnvoted,
    MeetingsUpcoming,
    RecruitmentPending,
    SuggestionsPending,
    ChannelHealthAlerts,
    WorkflowFailures,
}

impl Subject {
    /// The module the subject belongs to, which is also its section; `None`
    /// for what only those who set the server up see.
    fn module(self) -> Option<&'static str> {
        match self {
            Self::BotPermissions | Self::BrokenReferences | Self::AdminRequestsPending => None,
            Self::TicketsPendingValidation | Self::TicketsUnclaimed => Some("tickets"),
            Self::BanAppealsPending => Some("ban_appeals"),
            Self::SanctionReportsMissing => Some("sanctions"),
            Self::AltDetections | Self::AltLinksPending => Some("double_accounts"),
            Self::AbsencesPending | Self::StaffTasksMine => Some("absences"),
            Self::PollsUnvoted => Some("polls"),
            Self::MeetingsUpcoming => Some("meetings"),
            Self::RecruitmentPending => Some("recruitment"),
            Self::SuggestionsPending => Some("suggestions"),
            Self::ChannelHealthAlerts => Some("channel_health"),
            Self::WorkflowFailures => Some("workflows"),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Preview {
    id: String,
    label: String,
    /// When it was sent, is due or starts.
    at: Option<String>,
}

impl Preview {
    fn new(id: String, label: String, at: Option<&NaiveDateTime>) -> Self {
        Self {
            id,
            label,
            at: at.map(iso_date),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    key: Subject,
    severity: Severity,
    count: i64,
    /// The part of the reader: their sanctions without a report, their tasks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mine: Option<i64>,
    /// Since when the oldest one waits.
    oldest_at: Option<String>,
    /// The page where to settle it.
    href: String,
    preview: Vec<Preview>,
}

impl Task {
    /// The severest first, then what the reader has a part in, then what
    /// waits for the longest, then the most numerous.
    fn rank(&self) -> impl Ord + use<> {
        (
            self.severity,
            self.mine.unwrap_or(0) == 0,
            self.oldest_at.is_none(),
            self.oldest_at.clone(),
            Reverse(self.count),
        )
    }
}

/// What is left to set up.
#[derive(Serialize, Deserialize)]
struct Setup {
    done: usize,
    total: usize,
    missing: Vec<Gap>,
}

#[derive(Serialize, Deserialize)]
struct Gap {
    key: String,
    label: String,
    href: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    why: String,
}

/// What every reader of the server shares.
#[derive(Serialize, Deserialize)]
struct OfServer {
    tasks: Vec<Task>,
    setup: Option<Setup>,
}

/// What belongs to the reader.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfReader {
    /// Their sanctions still without a report.
    reports_mine: i64,
    tasks: Vec<Task>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let sections = Sections::of_any_module(&engine.db, &member).await?;
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let user_id = member.session.user_id.as_str();
    let (server, reader) = tokio::join!(
        of_server(&engine, &member.guild_id, &data_id, &sections),
        of_reader(&engine, &member.guild_id, &data_id, user_id, &sections),
    );
    let reader = reader?;

    let is_admin = member.access.can_manage_settings();
    let mut tasks = server.tasks;
    tasks.extend(reader.tasks);
    tasks.retain(|task| match task.key.module() {
        _ if is_admin => true,
        Some(section) => !sections.hides(section),
        None => false,
    });
    for task in &mut tasks {
        if task.key == Subject::SanctionReportsMissing && reader.reports_mine > 0 {
            task.mine = Some(reader.reports_mine);
        }
    }
    tasks.sort_by_cached_key(Task::rank);
    let setup = server
        .setup
        .filter(|setup| is_admin && !setup.missing.is_empty());
    Ok(Json(json!({
        "tasks": tasks,
        "setup": setup,
        "generatedAt": iso_date(&now()),
    }))
    .into_response())
}

/// What can't be read is left out: the rest of the list still helps.
async fn of_server(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    sections: &Sections,
) -> OfServer {
    // Not the key of the bot, which keeps its French texts there.
    let lang = current_lang().code();
    let key = format!("guild:{guild_id}:home-tasks:{lang}");
    if let Some(kept) = kept(engine, &key).await
        && let Ok(kept) = serde_json::from_value(kept)
    {
        return kept;
    }
    let db = &engine.db;
    let (mut tasks, faults, setup) = tokio::join!(
        queues::waiting(db, guild_id, data_id, sections),
        faults::found(db, guild_id, sections),
        left_to_set_up(db, guild_id),
    );
    let is_whole = faults.is_some();
    tasks.extend(faults.into_iter().flatten());
    let found = OfServer {
        tasks,
        setup: setup.unwrap_or_else(|error| {
            tracing::error!(%error, guild_id, "parcours de configuration illisible");
            None
        }),
    };
    // Without Discord, the faults are asked for again at the next reading.
    if is_whole {
        keep(engine, &key, &json!(found), KEPT_SECONDS).await;
    }
    found
}

async fn of_reader(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    sections: &Sections,
) -> Result<OfReader, DbErr> {
    let key = format!("guild:{guild_id}:home-tasks:{user_id}");
    if let Some(kept) = kept(engine, &key).await
        && let Ok(kept) = serde_json::from_value(kept)
    {
        return Ok(kept);
    }
    let found = reader::waiting(&engine.db, data_id, user_id, sections).await?;
    keep(engine, &key, &json!(found), KEPT_SECONDS).await;
    Ok(found)
}

/// `None` for a server the database doesn't know.
async fn left_to_set_up(db: &ADb, guild_id: &str) -> Result<Option<Setup>, DbErr> {
    let Some(progress) = Progress::read(db, guild_id).await? else {
        return Ok(None);
    };
    let steps = progress.steps();
    Ok(Some(Setup {
        done: steps.iter().filter(|step| step.done).count(),
        total: steps.len(),
        // The time zone has a default: it is never really missing.
        missing: steps
            .into_iter()
            .filter(|step| !step.done && step.key != "timezone")
            .map(|step| Gap {
                key: step.key.to_string(),
                label: step.label.into_owned(),
                href: step.href.to_string(),
                detail: step.detail.map(|detail| detail.into_owned()),
                why: step.why.into_owned(),
            })
            .collect(),
    }))
}

/// `text` on one line, cut with an ellipsis past `longest`.
fn shortened(text: &str, longest: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if sent_values::length(&line) <= longest {
        return line;
    }
    format!("{}…", sent_values::cut(&line, longest - 1))
}

/// The first of `names` that holds something.
fn first_filled<'a>(names: &[Option<&'a str>]) -> Option<&'a str> {
    names
        .iter()
        .copied()
        .flatten()
        .find(|name| !name.is_empty())
}
