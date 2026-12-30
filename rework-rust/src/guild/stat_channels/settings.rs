//! What a server chose for its counters: the column `Guild.statsConfig`, as
//! `statsConfig.ts` describes it. The collections of past messages and members keep where
//! they are in the same column.
use runique::prelude::serde_json::Value;

use crate::words::{Figure, put};

const UNNAMED: &str = "Stat : {count}";

/// The counters every server is offered: the start of their fields, what they count, and
/// the text of the bot that names them. The one of a role has its own field besides.
static OFFERED: [(&str, Option<Figure>, &str); 6] = [
    (
        "member",
        Some(Figure::Members),
        "setup_template_stats_members",
    ),
    ("bot", Some(Figure::Bots), "setup_template_stats_bots"),
    ("role", None, "setup_template_stats_staff"),
    (
        "channel",
        Some(Figure::Channels),
        "setup_template_stats_channels",
    ),
    (
        "category",
        Some(Figure::Categories),
        "setup_template_stats_categories",
    ),
    (
        "activity",
        Some(Figure::Activity),
        "setup_template_stats_active24h",
    ),
];

/// The name of a counter, before anything is replaced in it.
pub enum Name {
    Written(String),
    /// A text of the bot, in the language of the server.
    Usual(&'static str),
}

pub struct Counter {
    pub channel_id: String,
    pub name: Name,
    pub counts: Figure,
    /// The number the server wants to reach.
    pub goal: Option<i64>,
}

pub struct StatChannels {
    /// Those turned on, in the order they are renamed.
    pub counters: Vec<Counter>,
    /// What `{roleCount}` is, in any name: the figure of the offered counter of a role.
    pub role: Figure,
}

impl StatChannels {
    pub fn read(saved: &Value) -> Self {
        let role = match (text(saved, "roleChannelId"), text(saved, "roleTargetId")) {
            (Some(_), Some(role_id)) => Figure::OfRole(role_id.to_string()),
            _ => Figure::Nothing,
        };
        let offered = OFFERED.iter().filter_map(|(key, counts, usual)| {
            let channel_id = text(saved, &format!("{key}ChannelId"))?;
            let counts = counts.as_ref().unwrap_or(&role);
            // With a channel and no word about it, it is on.
            let is_off = saved[format!("{key}Enabled")] == Value::Bool(false);
            if is_off || *counts == Figure::Nothing {
                return None;
            }
            let written = text(saved, &format!("{key}Template"));
            Some(Counter {
                channel_id: channel_id.to_string(),
                name: written.map_or(Name::Usual(usual), |name| Name::Written(name.to_string())),
                counts: counts.clone(),
                goal: None,
            })
        });
        let own = saved["customStats"].as_array().into_iter().flatten();
        let counters = offered.chain(own.filter_map(own_counter)).collect();
        Self { counters, role }
    }
}

/// One the server made itself; `None` when it is off or has no channel.
fn own_counter(saved: &Value) -> Option<Counter> {
    if saved["enabled"] != Value::Bool(true) {
        return None;
    }
    let name = text(saved, "template").unwrap_or(UNNAMED);
    let goal = &saved["goalTarget"];
    Some(Counter {
        channel_id: text(saved, "channelId")?.to_string(),
        name: Name::Written(name.to_string()),
        counts: counted(saved),
        goal: goal
            .as_i64()
            .or_else(|| goal.as_f64().map(|goal| goal as i64)),
    })
}

fn counted(saved: &Value) -> Figure {
    match text(saved, "type") {
        // The goal is a number of members.
        Some("members" | "goal") => Figure::Members,
        Some("bots") => Figure::Bots,
        Some("online") => Figure::Online,
        Some("voice") => Figure::Voice,
        Some("channels") => Figure::Channels,
        Some("categories") => Figure::Categories,
        Some("activity") => Figure::Activity,
        Some("boosts") => Figure::Boosts,
        Some("role") => text(saved, "roleTargetId").map_or(Figure::Nothing, |role_id| {
            Figure::OfRole(role_id.to_string())
        }),
        _ => Figure::Nothing,
    }
}

/// A text left empty is none.
fn text<'a>(saved: &'a Value, name: &str) -> Option<&'a str> {
    saved[name].as_str().filter(|text| !text.is_empty())
}

impl Counter {
    /// `text` with what this counter is at, and the goal it has.
    pub fn put_count(&self, text: String, count: i64) -> String {
        let goal = self.goal.unwrap_or(0);
        let left = if goal > count { goal - count } else { 0 };
        let text = put(text, &["{restant}", "{remaining}"], &left.to_string());
        let text = put(text, &["{count}"], &count.to_string());
        let text = put(text, &["{goal}", "{objectif}"], &goal.to_string());
        // Without a goal, it is the number of members.
        match self.goal {
            Some(goal) => put(text, &["{membreObjectif}"], &goal.to_string()),
            None => text,
        }
    }
}
