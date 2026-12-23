//! `GET /api/admin/analytics/export.csv?view=`: what a tab of the statistics
//! shows, for a spreadsheet.
use runique::axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Admin, Asked, Period, cohorts, funnel, module_conversion, paris_day, revenue, risks, segments,
    sent, servers, setup_funnel,
};
use crate::common::response::Failure;

const MOST_SERVERS: u64 = 1000;

type Row = Vec<String>;

/// A table: the name of its file, its head and its rows.
struct Table {
    name: &'static str,
    head: Row,
    rows: Vec<Row>,
}

/// `12.50` for 1250 cents.
fn euros(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

fn optional<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(String::new, |value| value.to_string())
}

fn yes_or_no(is_so: bool) -> String {
    if is_so { "OUI" } else { "NON" }.to_string()
}

fn head<const COLUMNS: usize>(names: [&str; COLUMNS]) -> Row {
    names.map(str::to_string).to_vec()
}

fn cell(text: &str) -> String {
    if text.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// The mark at the start tells Excel that the accents are in UTF-8.
fn written(table: &Table) -> String {
    let line = |row: &Row| {
        let cells: Vec<String> = row.iter().map(|text| cell(text)).collect();
        cells.join(",")
    };
    let rows: Vec<String> = table.rows.iter().map(line).collect();
    format!("\u{feff}{}\r\n{}\r\n", line(&table.head), rows.join("\r\n"))
}

async fn funnel_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    let steps = funnel::steps(db, asked).await?;
    let rows = steps.iter().map(|step| {
        vec![
            step.step.to_string(),
            step.label.to_string(),
            step.count.to_string(),
            step.conversion_previous.to_string(),
            step.conversion_top.to_string(),
            optional(step.median_duration_seconds),
        ]
    });
    Ok(Table {
        name: "funnel",
        head: head([
            "Étape",
            "Libellé",
            "Nombre",
            "Conversion étape précédente (%)",
            "Conversion sommet (%)",
            "Délai médian (s)",
        ]),
        rows: rows.collect(),
    })
}

async fn setup_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    let funnel = setup_funnel::count(db, asked).await?;
    let rows = funnel.screens.iter().map(|screen| {
        vec![
            screen.step.to_string(),
            screen.eligible.to_string(),
            screen.reached.to_string(),
            screen.drop_off_count.to_string(),
            screen.drop_off_rate.to_string(),
            screen.backtracks.to_string(),
            optional(screen.median_duration_seconds),
        ]
    });
    Ok(Table {
        name: "onboarding-funnel",
        head: head([
            "Étape",
            "Éligibles",
            "Atteints",
            "Abandons",
            "Taux d'abandon (%)",
            "Retours arrière",
            "Délai médian (s)",
        ]),
        rows: rows.collect(),
    })
}

async fn revenue_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    let days = revenue::days(db, &Period::asked(asked)?).await?;
    let rows = days.iter().map(|day| {
        vec![
            day.date_key.clone(),
            euros(day.mrr_cents),
            euros(day.collected_cents),
            day.paying_count.to_string(),
        ]
    });
    Ok(Table {
        name: "revenue",
        head: head(["Date", "MRR (€)", "Encaissé (€)", "Serveurs payants"]),
        rows: rows.collect(),
    })
}

async fn cohorts_table(db: &ADb) -> Result<Table, Failure> {
    let cohorts = cohorts::count(db).await?;
    let rows = cohorts.iter().map(|cohort| {
        let mut row = vec![
            cohort.month.clone(),
            cohort.servers.to_string(),
            euros(cohort.cents),
        ];
        row.extend(cohort.periods.iter().map(|left| {
            let left = left.as_ref();
            optional(left.map(|left| super::percent(left.servers, cohort.servers)))
        }));
        row
    });
    let mut head = head(["Cohorte", "Serveurs initiaux", "MRR initial (€)"]);
    head.extend((0..=cohorts::LAST_PERIOD).map(|period| format!("M{period} (%)")));
    Ok(Table {
        name: "cohorts",
        head,
        rows: rows.collect(),
    })
}

async fn segments_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    let segments = segments::count(db, asked).await?;
    let rows = segments.iter().map(|segment| {
        vec![
            segment.bucket.clone(),
            segment.guilds.to_string(),
            segment.paying.to_string(),
            segment.conversion_rate.to_string(),
            euros(segment.mrr_cents),
            euros(segment.arpa_cents),
            segment.churned.to_string(),
            segment.churn_rate.to_string(),
        ]
    });
    Ok(Table {
        name: "segments",
        head: head([
            "Segment",
            "Serveurs",
            "Payants",
            "Conversion (%)",
            "MRR (€)",
            "ARPA (€)",
            "Churnés",
            "Taux de churn (%)",
        ]),
        rows: rows.collect(),
    })
}

async fn modules_table(db: &ADb) -> Result<Table, Failure> {
    let modules = module_conversion::count(db).await?;
    let rows = modules.iter().map(|module| {
        vec![
            module.module.to_string(),
            module.enabled_guilds.to_string(),
            module.activation_rate.to_string(),
            module.used_lately.to_string(),
            module.conversion_with_module.to_string(),
            module.conversion_without_module.to_string(),
            module.sample_count_with.to_string(),
            module.sample_count_without.to_string(),
            yes_or_no(module.sample_too_low),
        ]
    });
    Ok(Table {
        name: "modules",
        head: head([
            "Module",
            "Activé sur (serveurs)",
            "Taux d'activation (%)",
            "Utilisé (30j)",
            "Conversion avec module (%)",
            "Conversion sans module (%)",
            "Échantillon avec",
            "Échantillon sans",
            "Échantillon faible",
        ]),
        rows: rows.collect(),
    })
}

async fn servers_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    // The tab's cut isn't the list's: only its filter counts.
    let filter = asked.get("filter").cloned();
    let filter = filter.map(|filter| ("filter".to_string(), filter));
    let servers = servers::list(db, &filter.into_iter().collect(), 0, MOST_SERVERS).await?;
    let rows = servers.into_iter().map(|server| {
        vec![
            server.guild_id,
            server.name,
            server.plan,
            optional(server.interval),
            euros(i64::from(server.mrr_cents)),
            server.member_count.unwrap_or(0).to_string(),
            optional(server.source),
            server.status.to_string(),
            yes_or_no(server.is_out_of_tier),
            optional(server.invited_at),
        ]
    });
    Ok(Table {
        name: "guilds",
        head: head([
            "Identifiant",
            "Nom",
            "Offre",
            "Période",
            "MRR (€)",
            "Membres",
            "Provenance",
            "Statut",
            "Hors palier",
            "Arrivée",
        ]),
        rows: rows.collect(),
    })
}

async fn risks_table(db: &ADb) -> Result<Table, Failure> {
    let risks = risks::find(db).await?;
    let kinds = [
        ("Impayé", risks.past_due),
        ("Résiliation programmée", risks.cancel_scheduled),
        ("Essai expirant", risks.trial_expiring_soon),
        ("Payé inactif", risks.paid_inactive),
    ];
    let rows = kinds.into_iter().flat_map(|(kind, servers)| {
        servers.into_iter().map(move |server| {
            vec![
                kind.to_string(),
                server.guild_id,
                server.name,
                server.plan,
                euros(i64::from(server.mrr_cents)),
                server.reason.to_string(),
                optional(server.due_at),
            ]
        })
    });
    Ok(Table {
        name: "risks",
        head: head([
            "Catégorie",
            "Identifiant",
            "Nom",
            "Offre",
            "MRR à risque (€)",
            "Motif",
            "Échéance / Détails",
        ]),
        rows: rows.collect(),
    })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let table = match sent(&asked, "view").unwrap_or("funnel") {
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
    Ok((headers, written(&table)).into_response())
}
