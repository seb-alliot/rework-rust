//! `GET /wellbeing/journal`: a year of what was done in the cell and of its
//! emergency accesses, for a spreadsheet. Never what a case holds.
use std::cmp::Reverse;

use chrono::TimeDelta;
use runique::{axum::http::header, prelude::*};

use crate::{Cell, JOURNAL};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_settings::dashboard_audit_log as entry;
use entities_support::wellbeing_break_glass_log as emergency;
use guild_core::{access::InGuild, journal};

const DAYS: i64 = 365;
const MOST_ENTRIES: u64 = 5000;
const MOST_EMERGENCIES: u64 = 1000;
const HEAD: &str = "date,source,auteur,action,details\r\n";

struct Line {
    date: NaiveDateTime,
    source: &'static str,
    actor: String,
    action: String,
    details: String,
}

fn of_emergency(access: emergency::Model) -> Line {
    let named = |label: &str, name: Option<String>| {
        name.filter(|name| !name.is_empty())
            .map(|name| format!("{label} : {name}"))
    };
    let details = [
        Some(format!("Motif : {}", access.reason)),
        named("Décision", access.approved_by_name),
        named("Arrêté par", access.ended_by_name),
        Some(format!("Échéance : {}", iso_date(&access.expires_at))),
    ];
    let details: Vec<String> = details.into_iter().flatten().collect();
    Line {
        date: access.created_at,
        source: "acces-urgence",
        actor: access.actor_name,
        action: access.status,
        details: details.join(" · "),
    }
}

/// A spreadsheet runs a cell that starts like a formula: it is prefixed.
fn cell_of_sheet(text: &str) -> String {
    let prefix = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", text.replace('"', "\"\""))
}

fn lines_as_file(lines: &[Line]) -> String {
    let mut file = String::from(HEAD);
    for line in lines {
        let date = iso_date(&line.date);
        let cells = [
            date.as_str(),
            line.source,
            &line.actor,
            &line.action,
            &line.details,
        ];
        file.push_str(&cells.map(cell_of_sheet).join(","));
        file.push_str("\r\n");
    }
    file
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team_or_director(db, member).await?;
    let since = now() - TimeDelta::days(DAYS);
    type Row = (NaiveDateTime, String, String, String);
    let entries = entry::Entity::find()
        .select_only()
        .columns([
            entry::Column::DateIso,
            entry::Column::User,
            entry::Column::Action,
            entry::Column::Details,
        ])
        .filter(entry::Column::GuildId.eq(cell.guild_id()))
        .filter(entry::Column::Module.eq(JOURNAL))
        .filter(entry::Column::DateIso.gte(since))
        .order_by_desc(entry::Column::DateIso)
        .limit(MOST_ENTRIES)
        .into_tuple::<Row>()
        .all(db);
    let emergencies = emergency::Entity::find()
        .filter(emergency::Column::GuildId.eq(cell.guild_id()))
        .filter(emergency::Column::CreatedAt.gte(since))
        .order_by_desc(emergency::Column::CreatedAt)
        .limit(MOST_EMERGENCIES)
        .all(db);
    let (entries, emergencies) = tokio::try_join!(entries, emergencies)?;

    let mut lines: Vec<Line> = entries
        .into_iter()
        .map(|(date, actor, action, details)| Line {
            date,
            source: "audit",
            actor,
            action,
            details,
        })
        .collect();
    lines.extend(emergencies.into_iter().map(of_emergency));
    lines.sort_by_key(|line| Reverse(line.date));

    let details = format!("Journal exporté ({} entrées).", lines.len());
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Journal Cellule de suivi",
        details: &details,
        kind: "Sécurité",
        channel_id: None,
    };
    journal::note(db, &cell.member, entry).await;
    let name = format!("journal-cellule-bien-etre-{}.csv", cell.guild_id());
    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
        (header::CACHE_CONTROL, "no-store".to_owned()),
    ];
    Ok((headers, lines_as_file(&lines)).into_response())
}
