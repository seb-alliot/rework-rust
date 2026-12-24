//! `GET /api/admin/analytics/export.csv?view=`: what a tab of the statistics
//! shows, for a spreadsheet.
mod tables;

use runique::{
    axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE},
    prelude::*,
};

use super::{Admin, Asked, paris_day, text_asked};
use base::common::web::response::Failure;
use tables::{
    cohorts_table, funnel_table, head, modules_table, revenue_table, risks_table, segments_table,
    servers_table, setup_table,
};

type Row = Vec<String>;

/// A table: the name of its file, its head and its rows.
struct Table {
    name: &'static str,
    head: Row,
    rows: Vec<Row>,
}

fn csv_cell(text: &str) -> String {
    if text.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// The mark at the start tells Excel that the accents are in UTF-8.
fn table_as_csv(table: &Table) -> String {
    let line = |row: &Row| {
        let cells: Vec<String> = row.iter().map(|text| csv_cell(text)).collect();
        cells.join(",")
    };
    let rows: Vec<String> = table.rows.iter().map(line).collect();
    format!("\u{feff}{}\r\n{}\r\n", line(&table.head), rows.join("\r\n"))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let table = match text_asked(&asked, "view").unwrap_or("funnel") {
        "funnel" => funnel_table(db, &asked).await?,
        "onboarding" => setup_table(db, &asked).await?,
        "revenue" => revenue_table(db, &asked).await?,
        // The dashboard's own name for the cohorts.
        "cohorts" | "retention" => cohorts_table(db).await?,
        "segments" => segments_table(db, &asked).await?,
        "modules" => modules_table(db).await?,
        "guilds" => servers_table(db, &asked).await?,
        "risks" => risks_table(db).await?,
        _ => Table {
            name: "export",
            head: head(["Information"]),
            rows: vec![head(["Vue non reconnue"])],
        },
    };
    let today = paris_day(Utc::now().naive_utc());
    let file = format!("attachment; filename=\"kotbo-{}-{today}.csv\"", table.name);
    let headers = [
        (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
        (CONTENT_DISPOSITION, file),
    ];
    Ok((headers, table_as_csv(&table)).into_response())
}
