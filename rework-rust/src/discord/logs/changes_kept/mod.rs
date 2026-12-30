//! The changes of a server kept for the dashboard with what was there before
//! (`auditEvents.ts`, `auditDiffService.ts`), for the servers that asked for it. Unlike the
//! journals, nothing is posted. The labels stay in French, as the dashboard reads them.
pub mod channels;
mod differences;
pub mod members;
pub mod messages;
pub mod roles;
mod settings;

use runique::prelude::{
    serde_json::{self, Value},
    *,
};
use sea_query::OnConflict;

use self::differences::Change;
use crate::{journal::Who, waiting_lines::WaitingLines};
use base_database::db::now;
use entities_measures::audit_event::{ActiveModel, Column};

static WAITING: LazyLock<WaitingLines<ActiveModel>> = LazyLock::new(|| {
    let already_there = || OnConflict::column(Column::Id).do_nothing().to_owned();
    WaitingLines::new(50, Duration::from_secs(1), already_there, |_| {})
});

/// What changed, and into what.
struct Target {
    /// `MESSAGE`, `MEMBER`, `ROLE` or `CHANNEL`.
    kind: &'static str,
    id: u64,
    name: Option<String>,
    /// The channel it is, or is in, with its name.
    channel: Option<(u64, Option<String>)>,
}

/// The whole states, and what differs.
struct Compared {
    before: Value,
    after: Value,
    changes: Vec<Change>,
}

fn write(
    db: &ADb,
    guild: u64,
    event: &'static str,
    target: Target,
    compared: Compared,
    by: Option<Who>,
) {
    let changes = match serde_json::to_value(&compared.changes) {
        Ok(changes) => changes,
        Err(error) => {
            tracing::error!(%error, guild, event, "changement impossible à écrire");
            return;
        }
    };
    let fields = compared.changes.into_iter().map(|change| change.field);
    let (channel_id, channel_name) = match target.channel {
        Some((id, name)) => (Some(id.to_string()), name),
        None => (None, None),
    };
    let (executor_id, executor_name, reason) = match by {
        Some(who) => (Some(who.id), Some(who.tag), who.reason),
        None => (None, None, None),
    };
    let reason = reason.map(|reason| reason.trim().to_string());
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild.to_string()),
        event_type: Set(event.to_string()),
        target_type: Set(target.kind.to_string()),
        target_id: Set(target.id.to_string()),
        target_name: Set(target.name),
        executor_id: Set(executor_id),
        executor_name: Set(executor_name),
        channel_id: Set(channel_id),
        channel_name: Set(channel_name),
        before: Set(Some(compared.before)),
        after: Set(Some(compared.after)),
        changes: Set(changes),
        changed_fields: Set(Some(fields.collect())),
        reason: Set(reason.filter(|reason| !reason.is_empty())),
        created_at: Set(now()),
    };
    WAITING.add(db, row);
}

pub async fn write_before_stop(db: &ADb) {
    WAITING.write(db).await;
}
