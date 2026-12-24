//! Rôles par réaction: the roles taken and given back through the menus day
//! by day, then each role of a menu (taken, given back, balance, holders
//! now, curve). Only the clicks on the menus count: a role given by hand says
//! nothing of what the members choose. It follows the period alone.
use runique::prelude::*;

use crate::{
    answers::Anomaly,
    drawing::{
        chart_card::{Card, ChartCard, Metric, SERIES, relative_delta, written_number},
        time_series::Aggregate,
    },
    overview::{Ask, read_annotations},
};
use pages_core::dashboard::shared::{
    figures::{charts::spark, measures::Figure},
    writing::translated_texts::{change_in, text},
};

/// What the bot answers to `/analytics/reaction-roles/stats`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    totals: Totals,
    daily: Vec<Daily>,
    roles: Vec<Role>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    added: f64,
    removed: f64,
    net: f64,
    previous_added: f64,
    previous_removed: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Daily {
    date_key: String,
    added: f64,
    removed: f64,
    previous_added: f64,
    previous_removed: f64,
}

/// A menu or a role at `None` was deleted since; its clicks still count.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Role {
    menu_title: Option<String>,
    role_name: Option<String>,
    role_color: Option<String>,
    added: f64,
    removed: f64,
    net: f64,
    previous_added: f64,
    holders: Option<f64>,
    spark: Vec<f64>,
}

/// What `components/analytics/reaction_roles.html` shows.
#[derive(Serialize)]
pub struct ReactionRoles {
    is_empty: bool,
    card: Option<ChartCard>,
    figures: Vec<Figure>,
    compare: bool,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    role: String,
    color: String,
    menu: String,
    /// The length of its bar, in percent.
    fill: f64,
    added: String,
    change: String,
    removed: String,
    net: String,
    is_negative: bool,
    holders: String,
    spark: Option<String>,
    /// Searched in, lowercase.
    name: String,
    sort: Sort,
}

/// What the columns are sorted by, `-1` without a value.
#[derive(Serialize)]
struct Sort {
    added: f64,
    removed: f64,
    net: f64,
    holders: f64,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<ReactionRoles> {
    let settings = ask.settings;
    let path = format!(
        "/analytics/reaction-roles/stats?{}",
        settings.period_query()
    );
    let (answer, annotations) =
        tokio::join!(ask.visit.ask_bot::<Answer>(&path), read_annotations(ask),);
    let answer = answer?;
    let totals = &answer.totals;
    if totals.added + totals.removed == 0.0
        && totals.previous_added + totals.previous_removed == 0.0
    {
        return Some(ReactionRoles {
            is_empty: true,
            card: None,
            figures: Vec::new(),
            compare: settings.compare,
            rows: Vec::new(),
        });
    }
    let metric = |id,
                  label: &str,
                  color,
                  value: f64,
                  previous: f64,
                  daily: fn(&Daily) -> f64,
                  prev: fn(&Daily) -> f64| Metric {
        id,
        label: text(label),
        short: None,
        hint: None,
        color,
        format: written_number,
        value: written_number(value),
        delta: relative_delta(value, previous),
        previous: Some(written_number(previous)),
        invert: false,
        aggregate: Aggregate::Sum,
        daily: answer.daily.iter().map(daily).collect(),
        prev_daily: answer.daily.iter().map(prev).collect(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: true,
        tag: None,
    };
    let metrics = vec![
        metric(
            "added",
            "anx_rr_added",
            SERIES[0],
            totals.added,
            totals.previous_added,
            |day| day.added,
            |day| day.previous_added,
        ),
        metric(
            "removed",
            "anx_rr_removed",
            SERIES[1],
            totals.removed,
            totals.previous_removed,
            |day| day.removed,
            |day| day.previous_removed,
        ),
    ];
    let no_anomalies: &[Anomaly] = &[];
    let card = Card {
        settings,
        tab: "reaction-roles",
        metrics,
        dates: answer
            .daily
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations: &annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: !settings.is_custom(),
        here: ask.here.clone(),
    }
    .draw(None, None);
    let most_added = answer
        .roles
        .iter()
        .map(|role| role.added)
        .fold(1.0, f64::max);
    let mut roles: Vec<&Role> = answer.roles.iter().collect();
    roles.sort_by(|a, b| b.added.total_cmp(&a.added));
    Some(ReactionRoles {
        is_empty: false,
        card,
        figures: vec![
            Figure::new("anx_rr_net", written_number(totals.net)).hint(text("anx_rr_net_hint")),
            Figure::new("anx_rr_roles", written_number(answer.roles.len() as f64)),
        ],
        compare: settings.compare,
        rows: roles
            .into_iter()
            .map(|role| {
                let name = role
                    .role_name
                    .as_ref()
                    .map_or_else(|| text("anx_rr_role_deleted"), |name| format!("@{name}"));
                let menu = role
                    .menu_title
                    .clone()
                    .unwrap_or_else(|| text("anx_rr_menu_deleted"));
                Row {
                    name: format!(
                        "{} {}",
                        role.role_name.as_deref().unwrap_or_default(),
                        role.menu_title.as_deref().unwrap_or_default()
                    )
                    .to_lowercase(),
                    role: name,
                    color: role
                        .role_color
                        .clone()
                        .unwrap_or_else(|| "var(--on-surface-variant)".to_string()),
                    menu,
                    fill: (role.added / most_added * 100.0).max(2.0),
                    added: written_number(role.added),
                    change: relative_delta(role.added, role.previous_added).map_or_else(
                        || text("anx_delta_new"),
                        |delta| change_in(delta, "percent", "n"),
                    ),
                    removed: written_number(role.removed),
                    net: if role.net > 0.0 {
                        format!("+{}", written_number(role.net))
                    } else {
                        written_number(role.net)
                    },
                    is_negative: role.net < 0.0,
                    holders: role.holders.map_or_else(|| "–".to_string(), written_number),
                    spark: spark(&role.spark),
                    sort: Sort {
                        added: role.added,
                        removed: role.removed,
                        net: role.net,
                        holders: role.holders.unwrap_or(-1.0),
                    },
                }
            })
            .collect(),
    })
}
