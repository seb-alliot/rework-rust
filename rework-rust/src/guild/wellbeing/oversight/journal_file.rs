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

/// Writes a cell, quoted. A spreadsheet runs one that starts like a formula: it is
/// prefixed.
fn push_cell(file: &mut String, text: &str) {
    file.push('"');
    if text.starts_with(['=', '+', '-', '@']) {
        file.push('\'');
    }
    for (place, part) in text.split('"').enumerate() {
        if place > 0 {
            file.push_str("\"\"");
        }
        file.push_str(part);
    }
    file.push('"');
}

fn lines_as_file(lines: &[Line]) -> String {
    let mut file = String::from(HEAD);
    for line in lines {
        push_cell(&mut file, &iso_date(&line.date));
        for text in [line.source, &line.actor, &line.action, &line.details] {
            file.push(',');
            push_cell(&mut file, text);
        }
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
