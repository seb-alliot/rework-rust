//! What became of the announcement opened.
use runique::prelude::*;

use super::{NAMED_SERVERS, Status, delivery_status, moment};
use crate::{
    communication::broadcast::answers::{
        Deliveries, Delivery, Feedback, Feedbacks, Log, PollResults,
    },
    layout::visit::Visit,
};
use kotbo_administration::communication::broadcast;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, query_in, read_long_answer_or_say},
    writing::{
        local_dates::{DatedText, LocalDate},
        translated_texts::{number, text, text_with},
    },
};

/// An announcement opened beside the list. Each part says why it couldn't be
/// read, without hiding the others.
#[derive(Serialize)]
pub struct Report {
    pub(super) title: String,
    /// `None` when no feedback was asked.
    feedback: Option<Received>,
    feedback_failure: Option<String>,
    /// `None` without a poll.
    poll: Option<Poll>,
    poll_failure: Option<String>,
    failure: Option<String>,
    picks: Vec<Pick>,
    pub(super) rows: Vec<Line>,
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
pub(super) struct Line {
    pub(super) status: Status,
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
    pub(super) fn of(feedbacks: Vec<Feedback>) -> Self {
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
    pub(super) fn of(results: PollResults) -> Self {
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
    pub(super) fn of(delivery: Delivery) -> Self {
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
