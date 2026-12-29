//! Rôles par réaction: the roles taken and given back through the menus day
//! by day, then each role of a menu (taken, given back, balance, holders
//! now, curve). Only the clicks on the menus count: a role given by hand says
//! nothing of what the members choose. It follows the period alone.
use runique::prelude::*;

use guild_analytics::channels::role_menu_clicks;
use server_analytics_frame::{
    drawing::chart_card::{ChartCard, Metric, SERIES, relative_delta, written_number},
    overview::{Ask, read_annotations},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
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

/// `None` when the statistics can't be read.
pub async fn load(ask: &Ask<'_>) -> Option<ReactionRoles> {
    let settings = ask.settings;
    let path = format!(
        "/analytics/reaction-roles/stats?{}",
        settings.period_query()
    );
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            role_menu_clicks::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        read_annotations(ask),
    );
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
    let counted = |metric: Metric, now: f64, before: f64, daily: [fn(&Daily) -> f64; 2]| {
        let [daily, previous] = daily.map(|read| answer.daily.iter().map(read).collect());
        Metric {
            value: written_number(now),
            delta: relative_delta(now, before),
            previous: Some(written_number(before)),
            daily,
            prev_daily: previous,
            forecast: true,
            ..metric
        }
    };
    let metrics = vec![
        counted(
            Metric::plain("added", "anx_rr_added", SERIES[0], written_number),
            totals.added,
            totals.previous_added,
            [|day| day.added, |day| day.previous_added],
        ),
        counted(
            Metric::plain("removed", "anx_rr_removed", SERIES[1], written_number),
            totals.removed,
            totals.previous_removed,
            [|day| day.removed, |day| day.previous_removed],
        ),
    ];
    let dates = answer
        .daily
        .iter()
        .map(|day| day.date_key.clone())
        .collect();
    let may_forecast = !settings.is_custom();
    let card = ask.daily_card(
        settings,
        "reaction-roles",
        metrics,
        dates,
        &annotations,
        may_forecast,
    );
    let most_added = answer
        .roles
        .iter()
        .map(|role| role.added)
        .fold(1.0, f64::max);
    let role_count = answer.roles.len();
    let mut roles = answer.roles;
    roles.sort_by(|a, b| b.added.total_cmp(&a.added));
    Some(ReactionRoles {
        is_empty: false,
        card,
        figures: vec![
            Figure::new("anx_rr_net", written_number(totals.net)).hint(text("anx_rr_net_hint")),
            Figure::new("anx_rr_roles", written_number(role_count as f64)),
        ],
        compare: settings.compare,
        rows: roles
            .into_iter()
            .map(|role| Row::of(role, most_added))
            .collect(),
    })
}

impl Row {
    fn of(role: Role, most_added: f64) -> Self {
        let name = format!(
            "{} {}",
            role.role_name.as_deref().unwrap_or_default(),
            role.menu_title.as_deref().unwrap_or_default()
        );
        Self {
            name: name.to_lowercase(),
            role: role
                .role_name
                .map_or_else(|| text("anx_rr_role_deleted"), |name| format!("@{name}")),
            color: role
                .role_color
                .unwrap_or_else(|| "var(--on-surface-variant)".to_string()),
            menu: role
                .menu_title
                .unwrap_or_else(|| text("anx_rr_menu_deleted")),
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
    }
}
