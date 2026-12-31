//! What is done to all the members of the clans, one after the other: it lasts
//! minutes, and the pages follow it. One at a time on a server.
pub mod clearing;
pub mod deduplication;
pub mod distribution;
mod twin_role;

use std::time::{Duration, Instant};

use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use super::CLANS;
use base_bot::told::live_updates::{self, tell_pages};
use base_web::response::Failure;
use guild_core::{
    access::InGuild,
    server_tasks::{Progress, Task},
};

/// Between two members, at the pace Discord takes.
pub(crate) const MEMBER_PAUSE: Duration = Duration::from_millis(450);
/// The pages read everything again each time they are told.
const PAGES_PAUSE: Duration = Duration::from_secs(2);

/// Who starts a task, from the page of the clans or with `/clan`.
pub struct Asker {
    pub guild_id: String,
    /// The server whose clans this one uses.
    pub data_id: String,
    /// As the journal writes them.
    pub who: String,
}

impl Asker {
    fn from_page(member: &InGuild, data_id: String) -> Self {
        Self {
            guild_id: member.guild_id.clone(),
            data_id,
            who: member.written_name(),
        }
    }
}

/// The answer of a task that starts: what the page says of it.
pub(crate) fn said(message: String) -> Response {
    Json(json!({ "message": message })).into_response()
}

fn busy(under_way: &Progress) -> Failure {
    let what = match under_way.kind.as_str() {
        "distribute" => "api.clan_task_distribute",
        "dedupe" => "api.clan_task_dedupe",
        "rebalance" => "api.clan_task_rebalance",
        _ => "api.clan_task_clear",
    };
    let what = t(what).to_string();
    let how_far = if under_way.total > 0 {
        format!(" ({}/{})", under_way.processed, under_way.total)
    } else {
        String::new()
    };
    let why = tf("api.clan_task_busy", &[&what, &how_far]);
    Failure::wrong_saying(&why)
}

/// A task the pages of the server follow.
pub(crate) struct Followed {
    task: Task,
    guild_id: String,
    told_at: Option<Instant>,
}

impl Followed {
    /// Refused while another one is under way. Taken before anything is read:
    /// preparing lasts seconds, and two clicks would both start.
    pub async fn start(engine: &AEngine, guild_id: &str, kind: &str) -> Result<Self, Failure> {
        let task = Task::start(engine, CLANS, guild_id, kind).await;
        Ok(Self {
            task: task.map_err(|other| busy(&other))?,
            guild_id: guild_id.to_string(),
            told_at: None,
        })
    }

    pub async fn advance(&mut self, processed: usize, total: usize) {
        self.task.advance(processed, total).await;
        let is_early = self
            .told_at
            .is_some_and(|told_at| told_at.elapsed() < PAGES_PAUSE);
        if !is_early || processed == total {
            self.told_at = Some(Instant::now());
            tell_pages(&self.guild_id, live_updates::CLANS);
        }
    }

    pub async fn end(self) {
        self.task.end().await;
        tell_pages(&self.guild_id, live_updates::CLANS);
    }
}
