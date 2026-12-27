//! The slash commands: their uses day by day, the members using them, the
//! share that fails and how long they take, then each command, the members
//! using them most and the commands nobody uses any more. Before the count by
//! day there was only a total without dates: it is shown apart while the
//! period has nothing. It follows the period alone.
mod bot_answers;

use runique::prelude::*;

use bot_answers::{Answer, Command, Ever, Totals};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics as analytics;
use server_analytics_frame::{
    drawing::chart_card::{ChartCard, Metric, SERIES, relative_delta, written_number},
    overview::{Ask, read_annotations},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::{charts::spark, measures::Figure},
    writing::translated_texts::{change_in, decimal, percent, text, text_with},
};

/// Above it, in percent, a command fails too often.
const FAILING: f64 = 5.0;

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
            analytics::activity::commands::read(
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
    let all_time = bars(&answer.all_time.unwrap_or_default());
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
        value: written_number(totals.uses),
        delta: relative_delta(totals.uses, totals.previous_uses),
        previous: Some(written_number(totals.previous_uses)),
        daily: answer.daily.iter().map(|day| day.uses).collect(),
        prev_daily: answer.daily.iter().map(|day| day.previous).collect(),
        forecast: true,
        ..Metric::plain("uses", "anx_cmd_uses", SERIES[0], written_number)
    };
    let dates = answer
        .daily
        .iter()
        .map(|day| day.date_key.clone())
        .collect();
    let may_forecast = !settings.is_custom();
    let card = ask.daily_card(
        settings,
        "commands",
        vec![uses],
        dates,
        &annotations,
        may_forecast,
    );
    let most_used = answer
        .commands
        .iter()
        .map(|command| command.uses)
        .fold(1.0, f64::max);
    let mut commands: Vec<&Command> = answer.commands.iter().collect();
    commands.sort_by(|a, b| b.uses.total_cmp(&a.uses));
    let rows = commands
        .into_iter()
        .map(|command| Row::of(command, most_used, settings.compare))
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
        figures: figures(totals, settings.compare),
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

fn bars(all_time: &[Ever]) -> Vec<BarItem> {
    let most = all_time.iter().map(|ever| ever.count).fold(1.0, f64::max);
    all_time
        .iter()
        .map(|ever| BarItem {
            label: format!("/{}", ever.name),
            value_label: written_number(ever.count),
            percent: ever.count / most * 100.0,
            color: None,
        })
        .collect()
}

fn figures(totals: &Totals, compare: bool) -> Vec<Figure> {
    let mut users = Figure::new("anx_cmd_users", written_number(totals.users));
    if compare {
        users = users.since(totals.users, Some(totals.previous_users));
    }
    vec![
        users,
        Figure::new("anx_cmd_distinct", written_number(totals.commands)),
        Figure::new("anx_cmd_error_rate", written_rate(totals.error_rate))
            .hint(text("anx_cmd_error_rate_hint")),
        Figure::new("anx_cmd_avg_duration", milliseconds(totals.avg_ms)),
    ]
}

fn written_rate(rate: Option<f64>) -> String {
    rate.map_or_else(|| "–".to_string(), |rate| percent(rate, 1))
}

impl Row {
    fn of(command: &Command, most_used: f64, compare: bool) -> Self {
        Self {
            name: format!("/{}", command.name),
            uses: written_number(command.uses),
            share: percent(command.share, 0),
            change: compare.then(|| {
                relative_delta(command.uses, command.previous).map_or_else(
                    || text("anx_delta_new"),
                    |delta| change_in(delta, "percent", "n"),
                )
            }),
            users: written_number(command.users),
            errors: written_rate(command.error_rate),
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
        }
    }
}

/// `120 ms`, then `1,4 s`.
fn milliseconds(ms: Option<f64>) -> String {
    match ms {
        None => "–".to_string(),
        Some(ms) if ms < 1000.0 => format!("{} ms", written_number(ms)),
        Some(ms) => format!("{} s", decimal((ms / 100.0).round() / 10.0, 1)),
    }
}
