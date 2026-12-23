//! The announcements already sent or waiting for their time, and what became of
//! the one opened beside them.
use runique::prelude::*;

use super::{
    PATH,
    answers::{Deliveries, Delivery, Feedback, Feedbacks, Log, PollResults},
};
use crate::{
    administration::broadcast,
    pages::{
        administration::{figures::ZONE, visit::Visit},
        dashboard::shared::{
            local_dates::{DatedText, LocalDate, Written},
            page_links::query_of,
            route_answers::{path_with, query_in, read_long_answer_or_say},
            translated_texts::{number, text, text_with},
        },
    },
};

const SCHEDULED: &str = "SCHEDULED";
/// The servers named under the results of a poll.
const NAMED_SERVERS: usize = 5;

/// The status of an announcement, or of its delivery on a server.
#[derive(Serialize)]
struct Status {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
pub struct History {
    /// Why it couldn't be read.
    failure: Option<String>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    title: String,
    message: String,
    color: String,
    has_image: bool,
    status: Status,
    /// What the table is sorted by.
    status_key: String,
    succeeded_count: i64,
    created_at: i64,
    is_scheduled: bool,
    scheduled: Option<LocalDate>,
    succeeded: String,
    failed: String,
    has_failures: bool,
    total: String,
    date: LocalDate,
    username: Option<String>,
    /// The address of its report.
    opens: String,
    /// Asked before it is cancelled.
    cancel_question: String,
}

fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}

fn status_of(status: &str) -> Status {
    let (said, tone) = match status {
        "SENT" => ("adm_announce_sent", "success"),
        "SENDING" => ("adm_announce_pending", "info"),
        SCHEDULED => ("cns_bc_st_scheduled", "warning"),
        "CANCELLED" => ("camp_status_cancelled", "neutral"),
        "FAILED" => ("adm_announce_failed", "danger"),
        "DRAFT" => ("camp_status_draft", "neutral"),
        other => {
            return Status {
                label: other.to_string(),
                tone: "neutral",
            };
        }
    };
    Status {
        label: text(said),
        tone,
    }
}

fn delivery_status(status: &str) -> Status {
    let (said, tone) = match status {
        "SENT" => ("cns_bc_rep_sent", "success"),
        "FAILED" => ("adm_announce_failed", "danger"),
        _ => ("cns_bc_rep_skipped", "warning"),
    };
    Status {
        label: text(said),
        tone,
    }
}

impl History {
    pub fn of(read: &Result<Vec<Log>, String>) -> Self {
        Self {
            failure: read.as_ref().err().cloned(),
            rows: read
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(Row::of)
                .collect(),
        }
    }

    pub fn scheduled(&self) -> usize {
        Iterator::count(self.rows.iter().filter(|row| row.is_scheduled))
    }
}

impl Row {
    fn of(log: &Log) -> Self {
        let title = log.draft.title.clone().unwrap_or_default();
        let is_scheduled = log.status == SCHEDULED;
        let scheduled = log.scheduled_at.as_ref().filter(|_| is_scheduled);
        let image = log.draft.image_url.as_deref();
        Self {
            id: log.id.clone(),
            message: log.draft.message.clone(),
            color: log.draft.color.clone(),
            has_image: image.is_some_and(|image| !image.is_empty()),
            status: status_of(&log.status),
            status_key: log.status.clone(),
            succeeded_count: log.success_count,
            created_at: log.created_at.timestamp_millis(),
            is_scheduled,
            scheduled: scheduled.map(moment),
            succeeded: number(log.success_count),
            failed: number(log.fail_count),
            has_failures: log.fail_count > 0,
            total: text_with(
                "cns_announcement_targeted",
                &[("n", &number(log.total_targeted))],
            ),
            date: moment(&log.created_at),
            username: log.username.clone().filter(|name| !name.is_empty()),
            opens: format!(
                "{PATH}{}",
                query_of(&[("tab", "history"), ("open", &log.id)])
            ),
            cancel_question: text_with("cns_bc_cancel_ask", &[("title", &title)]),
            title,
        }
    }
}

/// An announcement opened beside the list. Each part says why it couldn't be
/// read, without hiding the others.
#[derive(Serialize)]
pub struct Report {
    title: String,
    /// `None` when no feedback was asked.
    feedback: Option<Received>,
    feedback_failure: Option<String>,
    /// `None` without a poll.
    poll: Option<Poll>,
    poll_failure: Option<String>,
    failure: Option<String>,
    picks: Vec<Pick>,
    rows: Vec<Line>,
}

#[derive(Serialize)]
struct Received {
    count: String,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    content: String,
    server: String,
    date: LocalDate,
}

#[derive(Serialize)]
struct Poll {
    votes: String,
    closes: Option<DatedText>,
    options: Vec<Counted>,
    turnout: Option<String>,
}

#[derive(Serialize)]
struct Counted {
    label: String,
    /// `12 · 40 %`
    said: String,
    percent: i64,
}

/// What narrows the servers of the report.
#[derive(Serialize)]
struct Pick {
    status: &'static str,
    label: String,
    count: String,
}

#[derive(Serialize)]
struct Line {
    status: Status,
    status_key: String,
    server: String,
    server_id: String,
    channel: String,
    reason: Option<String>,
}

/// What was read, then why it couldn't be; neither when nothing was asked.
fn read_or_why<T>(read: Option<Result<T, String>>) -> (Option<T>, Option<String>) {
    match read {
        Some(Ok(read)) => (Some(read), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    }
}

impl Report {
    pub async fn read(visit: &Visit, log: &Log) -> Self {
        let id = &log.id;
        let deliveries = async {
            let all = query_in("/deliveries?status=ALL")?;
            let announcement = path_with("announcement_id", id)?;
            broadcast::read_deliveries(visit.engine(), visit.admin(), announcement, all).await
        };
        let address = format!("/api/admin/broadcast/{}", urlencoding::encode(id));
        let has_poll = !log.draft.poll_options.is_empty();
        let label = log.draft.feedback_label.as_deref();
        let asks_feedback = label.is_some_and(|label| !label.is_empty());
        let (deliveries, poll, feedback) = tokio::join!(
            read_long_answer_or_say::<Deliveries>(deliveries),
            async {
                if !has_poll {
                    return None;
                }
                let address = format!("{address}/poll");
                Some(visit.ask_bot_or_say::<PollResults>(&address).await)
            },
            async {
                if !asks_feedback {
                    return None;
                }
                let address = format!("{address}/feedback");
                Some(visit.ask_bot_or_say::<Feedbacks>(&address).await)
            },
        );
        let (deliveries, failure) = match deliveries {
            Ok(read) => (read.deliveries, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        let (poll, poll_failure) = read_or_why(poll);
        let (feedback, feedback_failure) = read_or_why(feedback);
        let counted = |wanted: &str| {
            let of_it = deliveries.iter().filter(|one| one.status == wanted);
            Iterator::count(of_it)
        };
        let pick = |status, label: &str, count: usize| Pick {
            status,
            label: text(label),
            count: number(count as i64),
        };
        Self {
            title: log.draft.title.clone().unwrap_or_default(),
            feedback: feedback.map(|read| Received::of(read.feedbacks)),
            feedback_failure,
            poll: poll.map(Poll::of),
            poll_failure,
            failure,
            picks: vec![
                pick("", "cns_filter_all", deliveries.len()),
                pick("SENT", "camp_stat_sent", counted("SENT")),
                pick("FAILED", "camp_stat_failed", counted("FAILED")),
                pick("SKIPPED", "cns_bc_rep_skipped_all", counted("SKIPPED")),
            ],
            rows: deliveries.into_iter().map(Line::of).collect(),
        }
    }
}

impl Received {
    fn of(feedbacks: Vec<Feedback>) -> Self {
        Self {
            count: number(feedbacks.len() as i64),
            entries: feedbacks
                .into_iter()
                .map(|feedback| Entry {
                    content: feedback.content,
                    server: feedback.guild_name,
                    date: moment(&feedback.created_at),
                })
                .collect(),
        }
    }
}

impl Poll {
    fn of(results: PollResults) -> Self {
        let total = results.total;
        let named: Vec<String> = results
            .by_guild
            .iter()
            .take(NAMED_SERVERS)
            .map(|server| format!("{} ({})", server.guild_name, number(server.votes)))
            .collect();
        let mut servers = named.join(", ");
        let others = results.by_guild.len().saturating_sub(NAMED_SERVERS);
        if others > 0 {
            servers.push_str(&format!("… +{others}"));
        }
        Self {
            votes: text_with("cns_bc_rep_votes", &[("n", &number(total))]),
            closes: results
                .closes_at
                .as_ref()
                .map(|date| DatedText::of("cns_bc_rep_closes", moment(date))),
            options: results
                .options
                .into_iter()
                .map(|option| {
                    let percent = if total > 0 {
                        (option.votes as f64 / total as f64 * 100.0).round() as i64
                    } else {
                        0
                    };
                    let share = text_with("percent", &[("n", &number(percent))]);
                    Counted {
                        label: option.label,
                        said: format!("{} · {share}", number(option.votes)),
                        percent,
                    }
                })
                .collect(),
            turnout: (!servers.is_empty())
                .then(|| text_with("cns_bc_rep_turnout", &[("servers", &servers)])),
        }
    }
}

impl Line {
    fn of(delivery: Delivery) -> Self {
        let channel = delivery.channel_name.filter(|name| !name.is_empty());
        Self {
            status: delivery_status(&delivery.status),
            status_key: delivery.status,
            server: delivery.guild_name,
            server_id: delivery.guild_id,
            channel: match channel {
                Some(name) => format!("#{name}"),
                None => text("at_no_channel"),
            },
            reason: delivery.reason.filter(|reason| !reason.is_empty()),
        }
    }
}
