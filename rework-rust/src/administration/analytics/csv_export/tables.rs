//! What each tab gives, line by line.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Row, Table};
use crate::{
    Asked, Period, cohorts, funnel, module_conversion, revenue, risks, segments, servers,
    setup_funnel,
};
use base_web::response::Failure;

const MOST_SERVERS: u64 = 1000;

/// `12.50` for 1250 cents.
fn euros(cents: i64) -> String {
    format!("{:.2}", cents as f64 / 100.0)
}

fn optional<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(String::new, |value| value.to_string())
}

fn yes_or_no(is_so: bool) -> String {
    said(if is_so { "yes" } else { "no" })
}

/// The text `name` of these files.
fn said(name: &str) -> String {
    t(&format!("api.admin_csv_{name}")).into_owned()
}

/// A line of texts, by their names.
pub(super) fn head<const COLUMNS: usize>(names: [&str; COLUMNS]) -> Row {
    names.map(said).to_vec()
}

/// A group of servers, those without a value under a name of ours.
fn group_name(bucket: &str) -> String {
    let name = match bucket {
        "inconnu" => "dashboard.cns_an_seg_unknown",
        "principale" => "dashboard.cns_an_seg_main",
        "aucun" => "dashboard.cns_none",
        bucket => return bucket.to_string(),
    };
    t(name).into_owned()
}

pub(super) async fn funnel_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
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
            "step",
            "label",
            "count",
            "conversion_previous",
            "conversion_top",
            "median",
        ]),
        rows: rows.collect(),
    })
}

pub(super) async fn setup_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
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
            "step",
            "eligible",
            "reached",
            "abandoned",
            "abandon_rate",
            "backtracks",
            "median",
        ]),
        rows: rows.collect(),
    })
}

pub(super) async fn revenue_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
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
        head: head(["date", "mrr", "collected", "paying_servers"]),
        rows: rows.collect(),
    })
}

pub(super) async fn cohorts_table(db: &ADb) -> Result<Table, Failure> {
    let cohorts = cohorts::count(db).await?;
    let rows = cohorts.iter().map(|cohort| {
        let mut row = vec![
            cohort.month.clone(),
            cohort.servers.to_string(),
            euros(cohort.cents),
        ];
        row.extend(cohort.periods.iter().map(|left| {
            let left = left.as_ref();
            optional(left.map(|left| crate::percent(left.servers, cohort.servers)))
        }));
        row
    });
    let mut head = head(["cohort", "first_servers", "first_mrr"]);
    head.extend((0..=cohorts::LAST_PERIOD).map(|period| format!("M{period} (%)")));
    Ok(Table {
        name: "cohorts",
        head,
        rows: rows.collect(),
    })
}

pub(super) async fn segments_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
    let segments = segments::count(db, asked).await?;
    let rows = segments.iter().map(|segment| {
        vec![
            group_name(&segment.bucket),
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
            "segment",
            "servers",
            "paying",
            "conversion",
            "mrr",
            "arpa",
            "churned",
            "churn_rate",
        ]),
        rows: rows.collect(),
    })
}

pub(super) async fn modules_table(db: &ADb) -> Result<Table, Failure> {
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
            "module",
            "enabled_on",
            "activation_rate",
            "used",
            "conversion_with",
            "conversion_without",
            "sample_with",
            "sample_without",
            "sample_low",
        ]),
        rows: rows.collect(),
    })
}

pub(super) async fn servers_table(db: &ADb, asked: &Asked) -> Result<Table, Failure> {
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
            "id",
            "name",
            "plan",
            "period",
            "mrr",
            "members",
            "source",
            "status",
            "out_of_tier",
            "joined",
        ]),
        rows: rows.collect(),
    })
}

pub(super) async fn risks_table(db: &ADb) -> Result<Table, Failure> {
    let risks = risks::find(db).await?;
    let kinds = [
        ("unpaid", risks.past_due),
        ("ending", risks.cancel_scheduled),
        ("trial_ending", risks.trial_expiring_soon),
        ("unused", risks.paid_inactive),
    ];
    let rows = kinds.into_iter().flat_map(|(kind, servers)| {
        servers.into_iter().map(move |server| {
            vec![
                said(kind),
                server.guild_id,
                server.name,
                server.plan,
                euros(i64::from(server.mrr_cents)),
                server.reason.into_owned(),
                optional(server.due_at),
            ]
        })
    });
    Ok(Table {
        name: "risks",
        head: head([
            "category",
            "id",
            "name",
            "plan",
            "mrr_at_risk",
            "reason",
            "due",
        ]),
        rows: rows.collect(),
    })
}
