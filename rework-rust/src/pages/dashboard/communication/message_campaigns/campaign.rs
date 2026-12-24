//! A campaign and its messages, as they are kept.
use chrono_tz::Tz;
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{
    day_and_time, number, text, text_with,
};

const MINUTES_PER_HOUR: i64 = 60;

const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

pub(super) const DRAFT: &str = "DRAFT";

pub(super) const DIRECT_MESSAGE: &str = "DM";

/// Where a campaign is: the bot's word, its text, its tone.
const STATES: [(&str, &str, &str); 5] = [
    (DRAFT, "camp_status_draft", "neutral"),
    ("SCHEDULED", "camp_status_scheduled", "primary"),
    ("RUNNING", "camp_status_running", "success"),
    ("COMPLETED", "camp_status_completed", "neutral"),
    ("CANCELLED", "camp_status_cancelled", "danger"),
];

#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) campaigns: Vec<Campaign>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Campaign {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: Option<String>,
    pub(super) status: String,
    pub(super) start_at: Option<DateTime<Utc>>,
    pub(super) audience_role_ids: Vec<String>,
    pub(super) audience_exclude_role_ids: Vec<String>,
    pub(super) audience_min_level: Option<i64>,
    pub(super) audience_min_tenure_days: Option<i64>,
    pub(super) audience_inactive_days: Option<i64>,
    pub(super) target_guild_ids: Vec<String>,
    pub(super) invite_code: Option<String>,
    pub(super) steps: Vec<Step>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Step {
    pub(super) offset_minutes: i64,
    pub(super) delivery: String,
    pub(super) channel_id: Option<String>,
    pub(super) content: String,
    pub(super) embed: Option<Embed>,
    pub(super) status: String,
    delivered_count: i64,
    failed_count: i64,
    reaction_count: i64,
    last_error: Option<String>,
}

/// Not edited here, but sent back: saving the steps writes them all again.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Embed {
    title: String,
    pub(super) description: String,
    color: String,
    image_url: String,
}

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: Option<String>,
    pub(super) status: String,
    state: String,
    tone: &'static str,
    facts: Vec<Fact>,
    pub(super) steps: Vec<Line>,
    /// Only for a campaign that has begun.
    results: Option<Results>,
    launch_question: String,
    delete_question: String,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    label: String,
}

#[derive(Serialize)]
pub(super) struct Line {
    when: String,
    icon: &'static str,
    pub(super) content: String,
    delivered: Option<String>,
    failed: Option<String>,
    /// Why the whole step failed.
    error: Option<String>,
}

#[derive(Serialize)]
struct Results {
    sent: String,
    failed: String,
    reactions: String,
    /// `None` without an invite to count them.
    joins: Option<String>,
}

impl Campaign {
    fn has_begun(&self) -> bool {
        matches!(self.status.as_str(), "RUNNING" | "COMPLETED")
    }

    /// Whether the members who came with its invite are counted.
    pub(super) fn counts_joins(&self) -> bool {
        self.has_begun() && self.invite_code.is_some()
    }

    pub(super) fn shown(self, joins: Option<i64>, zone: &Tz) -> Card {
        let (state, tone) = STATES
            .into_iter()
            .find(|(status, ..)| *status == self.status)
            .map_or_else(
                || (self.status.clone(), "neutral"),
                |(_, name, tone)| (text(name), tone),
            );
        let count = |keeps: fn(&Step) -> bool| {
            self.steps
                .iter()
                .filter(|step| keeps(step))
                .count()
                .to_string()
        };
        let (total, sent) = (count(|_| true), count(|step| step.status == "SENT"));
        let direct = count(|step| step.delivery == DIRECT_MESSAGE);
        let mut facts = vec![Fact {
            icon: "layers",
            label: text_with("camp_steps_sent", &[("sent", &sent), ("total", &total)]),
        }];
        facts.extend(self.start_at.as_ref().map(|date| Fact {
            icon: "calendar",
            label: day_and_time(date, zone),
        }));
        if !self.target_guild_ids.is_empty() {
            let count = self.target_guild_ids.len().to_string();
            facts.push(Fact {
                icon: "share-2",
                label: text_with("camp_extra_servers", &[("count", &count)]),
            });
        }
        let sum = |of: fn(&Step) -> i64| number(self.steps.iter().map(of).sum());
        let results = self.has_begun().then(|| Results {
            sent: sum(|step| step.delivered_count),
            failed: sum(|step| step.failed_count),
            reactions: sum(|step| step.reaction_count),
            joins: joins.map(number),
        });
        let launch = if direct == "0" {
            text_with("camp_launch_confirm", &[("count", &total)])
        } else {
            text_with(
                "camp_launch_confirm_dm",
                &[("count", &total), ("dm", &direct)],
            )
        };
        let named = |name: &str| text_with(name, &[("name", &self.name)]);
        Card {
            launch_question: format!("{}\n\n{launch}", named("camp_launch_confirm_title")),
            delete_question: format!(
                "{}\n\n{}",
                named("camp_delete_confirm_title"),
                text("camp_delete_confirm_desc")
            ),
            steps: self.steps.into_iter().map(Step::line).collect(),
            id: self.id,
            name: self.name,
            description: self.description.filter(|text| !text.is_empty()),
            status: self.status,
            state,
            tone,
            facts,
            results,
        }
    }
}

impl Step {
    fn line(self) -> Line {
        let is_sent = self.status == "SENT";
        Line {
            when: offset_label(self.offset_minutes),
            icon: if self.delivery == DIRECT_MESSAGE {
                "mail"
            } else {
                "hash"
            },
            content: self.content,
            delivered: is_sent.then(|| number(self.delivered_count)),
            failed: (is_sent && self.failed_count > 0).then(|| number(self.failed_count)),
            error: (self.status == "FAILED").then(|| self.last_error.unwrap_or_default()),
        }
    }
}

/// `J−7 j`: how far from the campaign's date a step is sent.
pub(super) fn offset_label(minutes: i64) -> String {
    let distance = minutes.abs();
    let (name, count) = match distance {
        0 => return text("camp_day_zero"),
        _ if distance >= MINUTES_PER_DAY => ("camp_unit_days", MINUTES_PER_DAY),
        _ if distance >= MINUTES_PER_HOUR => ("camp_unit_hours", MINUTES_PER_HOUR),
        _ => ("camp_unit_minutes", 1),
    };
    let count = (distance as f64 / count as f64).round() as i64;
    let unit = text_with(name, &[("count", &number(count))]);
    let side = if minutes < 0 {
        "camp_offset_before"
    } else {
        "camp_offset_after"
    };
    text_with(side, &[("unit", &unit)])
}
