//! The slash commands: their uses day by day, the members using them, the
//! share that fails and how long they take, then each command, the members
//! using them most and the commands nobody uses any more. Before the count by
//! day there was only a total without dates: it is shown apart while the
//! period has nothing. It follows the period alone.
use runique::prelude::*;

use super::{
    answers::{Annotation, Anomaly},
    chart_card::{Card, ChartCard, Metric, SERIES, relative_delta, written_number},
    overview::{Ask, read_annotations},
    time_series::Aggregate,
};
use crate::guild::analytics;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::spark,
    measures::Figure,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{change_in, decimal, percent, text, text_with},
};

/// Above it, in percent, a command fails too often.
const FAILING: f64 = 5.0;

/// What the bot answers to `/analytics/commands/stats`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    totals: Totals,
    daily: Vec<Daily>,
    commands: Vec<Command>,
    top_users: Vec<User>,
    unused: Vec<String>,
    all_time: Option<Vec<Ever>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    uses: f64,
    previous_uses: f64,
    users: f64,
    previous_users: f64,
    commands: f64,
    error_rate: Option<f64>,
    avg_ms: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Daily {
    date_key: String,
    uses: f64,
    previous: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Command {
    name: String,
    uses: f64,
    previous: f64,
    users: f64,
    share: f64,
    error_rate: Option<f64>,
    avg_ms: Option<f64>,
    spark: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct User {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    uses: f64,
    commands: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ever {
    name: String,
    count: f64,
}

/// What `components/analytics/commands.html` shows.
#[derive(Serialize)]
pub struct Commands {
    /// Nothing was used, now or before: the total of old is shown alone.
    is_empty: bool,
    all_time: Vec<BarItem>,
    card: Option<ChartCard>,
    figures: Vec<Figure>,
    compare: bool,
    rows: Vec<Row>,
    users: Vec<TopUser>,
    unused: Vec<String>,
}

/// As `bar_list` of `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
struct BarItem {
    label: String,
    value_label: String,
    percent: f64,
    color: Option<&'static str>,
}

#[derive(Serialize)]
struct Row {
    name: String,
    uses: String,
    share: String,
    change: Option<String>,
    users: String,
    errors: String,
    is_failing: bool,
    duration: String,
    spark: Option<String>,
    /// The length of its bar, in percent of the most used.
    fill: f64,
    /// What the table is sorted by; `-1` for none.
    sort: Sorting,
}

#[derive(Serialize)]
struct Sorting {
    uses: f64,
    users: f64,
    errors: f64,
    duration: f64,
}

#[derive(Serialize)]
struct TopUser {
    rank: usize,
    member: ShownMember,
    commands: String,
    uses: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Commands> {
    let settings = ask.settings;
    let path = format!("/analytics/commands/stats?{}", settings.period_query());
    let (answer, annotations) = tokio::join!(
        read_answer::<Answer>(async {
            analytics::commands::read(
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
    let is_empty = totals.uses == 0.0 && totals.previous_uses == 0.0;
    let all_time = answer.all_time.unwrap_or_default();
    let most_ever = all_time.iter().map(|ever| ever.count).fold(1.0, f64::max);
    let all_time = all_time
        .iter()
        .map(|ever| BarItem {
            label: format!("/{}", ever.name),
            value_label: written_number(ever.count),
            percent: ever.count / most_ever * 100.0,
            color: None,
        })
        .collect();
    if is_empty {
        return Some(Commands {
            is_empty,
            all_time,
            card: None,
            figures: Vec::new(),
            compare: settings.compare,
            rows: Vec::new(),
            users: Vec::new(),
            unused: Vec::new(),
        });
    }
    let uses = Metric {
        id: "uses",
        label: text("anx_cmd_uses"),
        short: None,
        hint: None,
        color: SERIES[0],
        format: written_number,
        value: written_number(totals.uses),
        delta: relative_delta(totals.uses, totals.previous_uses),
        previous: Some(written_number(totals.previous_uses)),
        invert: false,
        aggregate: Aggregate::Sum,
        daily: answer.daily.iter().map(|day| day.uses).collect(),
        prev_daily: answer.daily.iter().map(|day| day.previous).collect(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: true,
        tag: None,
    };
    let no_anomalies: &[Anomaly] = &[];
    let annotations: &[Annotation] = &annotations;
    let card = Card {
        settings,
        tab: "commands",
        metrics: vec![uses],
        dates: answer
            .daily
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: !settings.is_custom(),
        here: ask.here.clone(),
    }
    .draw(None, None);
    let mut users_figure = Figure::new("anx_cmd_users", written_number(totals.users));
    if settings.compare {
        users_figure = users_figure.since(totals.users, Some(totals.previous_users));
    }
    let figures = vec![
        users_figure,
        Figure::new("anx_cmd_distinct", written_number(totals.commands)),
        Figure::new(
            "anx_cmd_error_rate",
            totals
                .error_rate
                .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
        )
        .hint(text("anx_cmd_error_rate_hint")),
        Figure::new("anx_cmd_avg_duration", milliseconds(totals.avg_ms)),
    ];
    let most_used = answer
        .commands
        .iter()
        .map(|command| command.uses)
        .fold(1.0, f64::max);
    let mut commands: Vec<&Command> = answer.commands.iter().collect();
    commands.sort_by(|a, b| b.uses.total_cmp(&a.uses));
    let rows = commands
        .into_iter()
        .map(|command| Row {
            name: format!("/{}", command.name),
            uses: written_number(command.uses),
            share: percent(command.share, 0),
            change: settings.compare.then(|| {
                match relative_delta(command.uses, command.previous) {
                    Some(delta) => change_in(delta, "percent", "n"),
                    None => text("anx_delta_new"),
                }
            }),
            users: written_number(command.users),
            errors: command
                .error_rate
                .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
            is_failing: command.error_rate.is_some_and(|rate| rate >= FAILING),
            duration: milliseconds(command.avg_ms),
            spark: spark(&command.spark),
            fill: (command.uses / most_used * 100.0).max(2.0),
            sort: Sorting {
                uses: command.uses,
                users: command.users,
                errors: command.error_rate.unwrap_or(-1.0),
                duration: command.avg_ms.unwrap_or(-1.0),
            },
        })
        .collect();
    let users = answer
        .top_users
        .iter()
        .enumerate()
        .map(|(at, user)| TopUser {
            rank: at + 1,
            member: members.show(
                &user.user_id,
                user.name.as_deref(),
                user.avatar_url.as_deref(),
            ),
            commands: text_with(
                "anx_cmd_user_commands",
                &[("count", &written_number(user.commands))],
            ),
            uses: written_number(user.uses),
        })
        .collect();
    Some(Commands {
        is_empty,
        all_time,
        card,
        figures,
        compare: settings.compare,
        rows,
        users,
        unused: answer
            .unused
            .iter()
            .map(|name| format!("/{name}"))
            .collect(),
    })
}

/// `120 ms`, then `1,4 s`.
fn milliseconds(ms: Option<f64>) -> String {
    match ms {
        None => "–".to_string(),
        Some(ms) if ms < 1000.0 => format!("{} ms", written_number(ms)),
        Some(ms) => format!("{} s", decimal((ms / 100.0).round() / 10.0, 1)),
    }
}
