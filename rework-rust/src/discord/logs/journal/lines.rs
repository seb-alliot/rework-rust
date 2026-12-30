//! The lines the dashboard shows of the journals (`auditLogger.ts`).
use runique::prelude::*;
use sea_query::OnConflict;

use crate::waiting_lines::WaitingLines;
use base_bot::told::live_updates::{AUDIT_LOGS, tell_pages};
use base_database::db::now;
use entities_settings::dashboard_audit_log as journal;

static WAITING: LazyLock<WaitingLines<journal::ActiveModel>> = LazyLock::new(|| {
    let already_there = || {
        OnConflict::column(journal::Column::Id)
            .do_nothing()
            .to_owned()
    };
    WaitingLines::new(50, Duration::from_secs(5), already_there, tell_dashboards)
});

pub struct Line {
    pub guild_id: String,
    pub channel_id: Option<String>,
    pub user: String,
    pub action: String,
    /// The name of the server.
    pub context: String,
    pub module: &'static str,
    pub details: String,
}

pub fn add(db: &ADb, line: Line) {
    let row = journal::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(line.guild_id),
        channel_id: Set(line.channel_id),
        user: Set(line.user),
        action: Set(line.action),
        context: Set(line.context),
        module: Set(line.module.to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(line.details),
        date_iso: Set(now()),
        created_at: Set(now()),
    };
    WAITING.add(db, row);
}

pub async fn write_before_stop(db: &ADb) {
    WAITING.write(db).await;
}

fn tell_dashboards(lines: &[journal::ActiveModel]) {
    let servers = lines.iter().filter_map(|line| line.guild_id.try_as_ref());
    let servers: HashSet<&String> = servers.collect();
    for guild_id in servers {
        tell_pages(guild_id, AUDIT_LOGS);
    }
}
