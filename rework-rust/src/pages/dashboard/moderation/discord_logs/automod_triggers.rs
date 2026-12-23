//! What Discord's own AutoMod stopped: the rules of Kotbo and those of the server.
use chrono_tz::Tz;
use runique::prelude::*;

use super::Tab;
use crate::guild::automod::discord_triggers;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    page_links::link_to,
    translated_texts::{day_and_time, number, text, text_with},
};

/// In days; the first one when nothing is asked.
const PERIODS: [(&str, &str); 3] = [
    ("7", "dam_period_7"),
    ("30", "dam_period_30"),
    ("90", "dam_period_90"),
];
const MOST_EVENTS: u32 = 100;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    pub days: String,
}

/// `/automod/discord-events`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    total: i64,
    events: Vec<Trigger>,
    by_rule: Vec<RuleCount>,
    top_users: Vec<MemberCount>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trigger {
    rule_name: String,
    action: String,
    keyword: Option<String>,
    content: Option<String>,
    created_at: DateTime<Utc>,
    user: Member,
}

#[derive(Deserialize)]
struct Member {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuleCount {
    rule_name: String,
    managed: bool,
    count: i64,
}

#[derive(Deserialize)]
struct MemberCount {
    name: String,
    count: i64,
}

#[derive(Serialize)]
pub struct AutomodTriggers {
    periods: Vec<Period>,
    rules_title: String,
    rules: Vec<Share>,
    members: Vec<Share>,
    events: Vec<Row>,
}

/// A link of `components/actions/filters.html`.
#[derive(Serialize)]
struct Period {
    label: String,
    href: String,
    active: bool,
}

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
struct Share {
    label: String,
    value_label: String,
    percent: i64,
}

#[derive(Serialize)]
struct Row {
    date: String,
    member: String,
    rule: String,
    action: String,
    /// What the rule found, and the whole message.
    found: String,
    message: String,
}

impl AutomodTriggers {
    pub async fn ask(visit: &Visit, asked: &Asked, zone: &Tz) -> Option<Self> {
        Self::ask_at(
            visit,
            asked,
            zone,
            link_to(visit.guild_id(), Tab::Automod.path()),
        )
        .await
    }

    /// The same, on the page at `page`: Security > Multi-accounts shows it too.
    pub async fn ask_at(visit: &Visit, asked: &Asked, zone: &Tz, page: String) -> Option<Self> {
        let (days, _) = PERIODS
            .into_iter()
            .find(|(days, _)| *days == asked.days)
            .unwrap_or(PERIODS[0]);
        let report = read_answer::<Report>(async {
            let path = format!("/automod/discord-events?days={days}&limit={MOST_EVENTS}");
            discord_triggers::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
        })
        .await?;
        // The address of Analytics already carries its period and filters.
        let joined = if page.contains('?') { '&' } else { '?' };
        Some(Self {
            periods: PERIODS
                .into_iter()
                .map(|(each, label)| Period {
                    label: text(label),
                    href: format!("{page}{joined}days={each}"),
                    active: each == days,
                })
                .collect(),
            rules_title: text_with("dam_by_rule", &[("total", &number(report.total))]),
            rules: shares(report.by_rule.into_iter().map(|rule| {
                let origin = text(if rule.managed {
                    "dam_kotbo"
                } else {
                    "dam_server"
                });
                (format!("{} · {origin}", rule.rule_name), rule.count)
            })),
            members: shares(
                report
                    .top_users
                    .into_iter()
                    .map(|member| (member.name, member.count)),
            ),
            events: report
                .events
                .into_iter()
                .map(|event| Row::of(event, zone))
                .collect(),
        })
    }
}

/// The widest bar is that of the highest count.
fn shares(counts: impl Iterator<Item = (String, i64)>) -> Vec<Share> {
    let counts: Vec<_> = counts.collect();
    let highest = counts.iter().map(|(_, count)| *count).max().unwrap_or(0);
    counts
        .into_iter()
        .map(|(label, count)| Share {
            label,
            value_label: number(count),
            percent: count * 100 / highest.max(1),
        })
        .collect()
}

impl Row {
    fn of(event: Trigger, zone: &Tz) -> Self {
        let message = event.content.unwrap_or_default();
        Self {
            date: day_and_time(&event.created_at, zone),
            member: event.user.name,
            rule: event.rule_name,
            action: text(match event.action.as_str() {
                "BLOCK" => "dam_action_block",
                "TIMEOUT" => "dam_action_timeout",
                _ => "dam_action_alert",
            }),
            found: event.keyword.unwrap_or_else(|| message.clone()),
            message,
        }
    }
}
