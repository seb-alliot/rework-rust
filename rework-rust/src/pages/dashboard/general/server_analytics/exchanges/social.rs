//! Social: how fast a ping gets an answer, and the members the others answer
//! and mention the most. Read from the logged messages: locked without them.
use runique::prelude::*;

use crate::{drawing::chart_card::written_number, overview::Ask, tools::advanced};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::text_with,
};

/// What `/analytics/advanced?section=social` answers.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    available: bool,
    ping_reaction: Ping,
    centrality: Vec<Central>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Ping {
    median_seconds: Option<f64>,
    samples: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Central {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    replies_received: f64,
    mentions_received: f64,
}

/// What `components/analytics/social.html` shows.
#[derive(Serialize)]
pub struct Social {
    /// The messages aren't logged: where to turn them on.
    locked_to: Option<String>,
    ping: String,
    samples: String,
    members: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    rank: usize,
    member: ShownMember,
    replies: String,
    mentions: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Social> {
    let answer: Answer = advanced::read(ask, "social").await?;
    if !answer.available {
        return Some(Social {
            locked_to: Some(link_to(ask.visit.guild_id(), "/channels-management")),
            ping: String::new(),
            samples: String::new(),
            members: Vec::new(),
        });
    }
    Some(Social {
        locked_to: None,
        ping: answer
            .ping_reaction
            .median_seconds
            .map_or_else(|| "-".to_string(), written_duration),
        samples: text_with(
            "an_adv_ping_samples",
            &[("count", &written_number(answer.ping_reaction.samples))],
        ),
        members: answer
            .centrality
            .iter()
            .enumerate()
            .map(|(index, central)| Row {
                rank: index + 1,
                member: members.show(
                    &central.user_id,
                    central.name.as_deref(),
                    central.avatar_url.as_deref(),
                ),
                replies: written_number(central.replies_received),
                mentions: written_number(central.mentions_received),
            })
            .collect(),
    })
}

/// In the largest unit, rounded: `40 s`, `12 min`, `3 h`, `2 j`.
fn written_duration(seconds: f64) -> String {
    let (key, count) = if seconds < 60.0 {
        ("an_adv_duration_seconds", seconds)
    } else if seconds < 3600.0 {
        ("an_adv_duration_minutes", (seconds / 60.0).round())
    } else if seconds < 86400.0 {
        ("an_adv_duration_hours", (seconds / 3600.0).round())
    } else {
        ("an_adv_duration_days", (seconds / 86400.0).round())
    };
    text_with(key, &[("n", &count.to_string())])
}
