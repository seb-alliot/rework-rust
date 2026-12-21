//! How the starboard does lately, and what keeps it from working.
use runique::prelude::*;

use super::{
    address,
    answer::{Answer, Stats},
    cards::{Card, Reader},
};
use crate::pages::dashboard::shared::{
    shown_members::ShownMember,
    translated_texts::{decimal, number, text, text_with},
};

/// What the bot counts.
const STATS_DAYS: i64 = 30;
/// From that many messages a day, being there means nothing.
const BUSY_A_DAY: i64 = 5;

#[derive(Serialize)]
pub struct Overview {
    figures: Vec<(String, String)>,
    advice: Option<Advice>,
    settings: String,
    top_title: String,
    top: Vec<Card>,
    /// What to say when there is none.
    none: String,
    best: String,
    authors_title: String,
    authors: Vec<Author>,
    channels_title: String,
    channels: Vec<Channel>,
}

#[derive(Serialize)]
pub struct Advice {
    /// As `components/feedback/callout.html` takes it.
    level: &'static str,
    title: String,
    text: String,
    /// What the button to the settings says, if they can help.
    action: Option<String>,
}

#[derive(Serialize)]
struct Author {
    member: ShownMember,
    line: String,
    href: String,
    label: String,
}

#[derive(Serialize)]
struct Channel {
    name: String,
    line: String,
    /// Out of the first one.
    percent: i64,
    href: String,
    label: String,
}

pub fn load(answer: Answer, advice: Option<Advice>, reader: &Reader) -> Overview {
    let id = reader.guild_id;
    let score = |value: Option<f64>| value.map_or_else(|| "-".to_string(), |v| decimal(v, 1));
    let Stats {
        posted_recent,
        avg_peak_recent,
        best_peak_recent,
        on_board,
        ..
    } = answer.stats;
    let most = answer.channel_stats.iter().map(|stats| stats.count).max();
    let most = most.unwrap_or(1).max(1);
    let entries = |filters: &[(&str, &str)]| address(id, "/entries", filters);
    Overview {
        figures: [
            ("starboard_stat_posted", number(posted_recent)),
            ("starboard_stat_avg", score(avg_peak_recent)),
            ("starboard_stat_best", score(best_peak_recent)),
            ("starboard_stat_on_board", number(on_board)),
        ]
        .into_iter()
        .map(|(label, value)| (lately(label), value))
        .collect(),
        advice,
        settings: address(id, "/settings", &[]),
        top_title: lately("starboard_top_title"),
        none: until_one_gets_there(answer.config.threshold),
        best: entries(&[("period", "month"), ("sort", "score")]),
        authors_title: lately("starboard_authors_title"),
        authors: answer
            .top_authors
            .iter()
            .map(|author| {
                let member = reader.author(
                    &author.author_id,
                    author.name.as_deref(),
                    author.avatar_url.as_deref(),
                );
                Author {
                    line: text_with(
                        "starboard_authors_line",
                        &[
                            ("count", &author.count.to_string()),
                            ("best", &author.best_score.to_string()),
                        ],
                    ),
                    href: entries(&[("member", &author.author_id)]),
                    label: text_with("starboard_member_history", &[("name", &member.name)]),
                    member,
                }
            })
            .collect(),
        channels_title: lately("starboard_channels_title"),
        channels: answer
            .channel_stats
            .iter()
            .map(|stats| {
                let name = reader.channel(Some(&stats.channel_id));
                Channel {
                    line: text_with(
                        "starboard_channels_line",
                        &[("count", &stats.count.to_string())],
                    ),
                    percent: stats.count * 100 / most,
                    href: entries(&[("channel", &stats.channel_id)]),
                    label: text_with("starboard_channel_show", &[("name", &name)]),
                    name,
                }
            })
            .collect(),
        top: answer
            .top_entries
            .into_iter()
            .map(|entry| reader.card(entry))
            .collect(),
    }
}

/// What to say when no message got there yet.
pub fn until_one_gets_there(threshold: i64) -> String {
    text_with(
        "starboard_top_empty_desc",
        &[("count", &threshold.to_string())],
    )
}

fn lately(name: &str) -> String {
    text_with(name, &[("days", &STATS_DAYS.to_string())])
}

/// The first thing to look at: `starboardAdvice` of the bot.
pub fn advice(answer: &Answer, channel: &str) -> Option<Advice> {
    let Answer {
        config,
        stats,
        health,
        ..
    } = answer;
    let advice = |level, title, words, action: &str| Advice {
        level,
        title,
        text: words,
        action: (!action.is_empty()).then(|| text(action)),
    };
    if config.channel_id.is_none() {
        Some(advice(
            "warning",
            text("starboard_advice_no_channel_title"),
            text("starboard_advice_no_channel_desc"),
            "starboard_advice_channel_action",
        ))
    } else if health.channel_found == Some(false) {
        Some(advice(
            "danger",
            text("starboard_advice_channel_gone_title"),
            text("starboard_advice_channel_gone_desc"),
            "starboard_advice_channel_action",
        ))
    } else if !health.missing_permissions.is_empty() {
        let missing = health.missing_permissions.iter();
        let missing: Vec<String> = missing.map(|name| permission(name)).collect();
        Some(advice(
            "danger",
            text("starboard_advice_permissions_title"),
            text_with(
                "starboard_advice_permissions_desc",
                &[("permissions", &missing.join(", ")), ("channel", channel)],
            ),
            "",
        ))
    } else if stats.posted_recent == 0 {
        stats.last_posted_at.map(|_| {
            advice(
                "info",
                lately("starboard_advice_quiet_title"),
                text("starboard_advice_quiet_desc"),
                "starboard_advice_threshold_action",
            )
        })
    } else {
        (stats.posted_recent >= BUSY_A_DAY * STATS_DAYS).then(|| {
            advice(
                "info",
                text("starboard_advice_busy_title"),
                text_with(
                    "starboard_advice_busy_desc",
                    &[("count", &BUSY_A_DAY.to_string())],
                ),
                "starboard_advice_threshold_action",
            )
        })
    }
}

fn permission(name: &str) -> String {
    match name {
        "ViewChannel" => text("starboard_permission_view"),
        "SendMessages" => text("starboard_permission_send"),
        "EmbedLinks" => text("starboard_permission_embed"),
        "AddReactions" => text("starboard_permission_react"),
        _ => name.to_string(),
    }
}
