//! Finding a server, and what may be given to it.
use runique::prelude::*;

use super::{MOST_FOUND, bot_health::SHADES};
use crate::{
    layout::figures::{ago, discord_image, share},
    overview::answers::{Announcement, Billing, Decision, Server},
};
use pages_core::dashboard::shared::{
    people::initial_avatars::initial_of,
    writing::translated_texts::{number, text_with},
};

#[derive(Serialize)]
pub(super) struct Finder {
    is_unread: bool,
    /// The largest servers.
    rows: Vec<Found>,
    /// Every server, the largest first, for the script that searches them.
    all: Vec<Found>,
}

#[derive(Clone, Serialize)]
struct Found {
    id: String,
    name: String,
    initial: String,
    icon: Option<String>,
    members: String,
}

/// A plan and how many servers have it.
#[derive(Serialize)]
pub(super) struct Offer {
    pub(super) name: String,
    pub(super) count: String,
    percent: String,
    width: f64,
    /// The number of its color.
    shade: usize,
}

#[derive(Serialize)]
pub(super) struct Sent {
    title: String,
    color: String,
    about: String,
    reached: String,
    /// `None` when every server got it.
    failed: Option<String>,
    targeted: String,
}

#[derive(Serialize)]
pub(super) struct Done {
    summary: String,
    has_succeeded: bool,
    age: String,
}

impl Finder {
    pub(super) fn of(servers: Option<Vec<Server>>) -> Self {
        let is_unread = servers.is_none();
        let mut servers = servers.unwrap_or_default();
        servers.sort_by_key(|server| std::cmp::Reverse(server.member_count));
        let all: Vec<Found> = servers.into_iter().map(Found::of).collect();
        Self {
            is_unread,
            rows: all.iter().take(MOST_FOUND).cloned().collect(),
            all,
        }
    }
}

impl Found {
    pub(super) fn of(server: Server) -> Self {
        Self {
            initial: initial_of(&server.name),
            icon: discord_image(server.icon.as_deref()),
            members: number(server.member_count),
            id: server.id,
            name: server.name,
        }
    }
}

/// The plans someone has, in the order of the bot.
pub(super) fn offers(billing: Billing) -> Vec<Offer> {
    let total = billing.counts.values().sum::<i64>() as f64;
    let Billing { plans, counts, .. } = billing;
    plans
        .into_iter()
        .enumerate()
        .filter_map(|(at, plan)| {
            let count = counts.get(&plan.key).copied().filter(|count| *count > 0)?;
            Some(Offer {
                name: plan.name,
                count: number(count),
                percent: share(count as f64, total, 0),
                width: count as f64 / total * 100.0,
                shade: at % SHADES,
            })
        })
        .collect()
}

impl Sent {
    pub(super) fn of(sent: Announcement) -> Self {
        let by = sent.username.unwrap_or(sent.sent_by);
        Self {
            title: sent.title,
            color: sent.color,
            about: format!("{} · {by}", ago(Some(&sent.created_at))),
            reached: number(sent.success_count),
            failed: (sent.fail_count > 0).then(|| number(sent.fail_count)),
            targeted: text_with(
                "cns_announcement_targeted",
                &[("n", &number(sent.total_targeted))],
            ),
        }
    }
}

impl Done {
    pub(super) fn of(decision: Decision) -> Self {
        Self {
            has_succeeded: decision.outcome == "OK",
            age: ago(Some(&decision.created_at)),
            summary: decision.summary,
        }
    }
}
