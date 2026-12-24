//! What the bot writes on Discord when a season opens, is about to end and ends,
//! as `packages/shared/src/seasons/announcement.ts` words it.
use runique::prelude::*;

use super::{PODIUM, Reader, answer::Season};
use base::common::writing::format::grouped_number;
use pages_core::dashboard::shared::writing::translated_texts::{day, text, text_with};

/// The XP between two members of the invented ranking.
const SAMPLE_GAP: i64 = 120;

/// The messages with their `{key}`s, in the server's language.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Labels {
    locale: String,
    start_title: String,
    start_body: String,
    rewards_heading: String,
    top_role_line: String,
    reward_coins: String,
    end_title: String,
    end_line: String,
    rewards_given_heading: String,
    reminder_title: String,
    reminder_body: String,
    tiers_heading: String,
    tier_line: String,
}

/// As `components/seasons/announcement_preview.html` takes it.
#[derive(Serialize)]
pub struct Announcement {
    label: String,
    title: String,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct Part {
    text: String,
    is_bold: bool,
}

/// Those `season` sends as it is saved; none without a channel to send them in.
pub fn announcements_of_season(season: &Season, reader: &Reader) -> Vec<Announcement> {
    let labels = reader.answer.announcement.as_ref();
    let Some(labels) = labels.filter(|_| season.announce_channel_id.is_some()) else {
        return Vec::new();
    };
    let writer = Writer {
        labels,
        season,
        reader,
    };
    let mut announcements = vec![writer.start()];
    if season.remind_before_end {
        announcements.push(writer.reminder());
    }
    announcements.push(writer.end());
    announcements
}

struct Writer<'a> {
    labels: &'a Labels,
    season: &'a Season,
    reader: &'a Reader<'a>,
}

impl Writer<'_> {
    fn start(&self) -> Announcement {
        let labels = self.labels;
        let mut lines = vec![fill_template(
            &labels.start_body,
            &[("date", &self.last_day())],
        )];
        let top_role = self.season.top_role_id.as_deref().map(|id| self.role(id));
        if !self.season.rewards().is_empty() || top_role.is_some() {
            lines.extend(heading(&labels.rewards_heading));
            lines.extend(
                top_role.map(|role| fill_template(&labels.top_role_line, &[("role", &role)])),
            );
            lines.extend(self.season.rewards().iter().map(|prize| {
                let reward = self.reward(prize.role_id.as_deref(), prize.coins);
                format!("#{} · {reward}", prize.target.rank)
            }));
        }
        if !self.season.tiers().is_empty() {
            lines.extend(heading(&labels.tiers_heading));
            lines.extend(self.season.tiers().iter().map(|prize| {
                let xp = self.number(prize.target.min_xp);
                let reward = self.reward(prize.role_id.as_deref(), prize.coins);
                fill_template(&labels.tier_line, &[("xp", &xp), ("reward", &reward)])
            }));
        }
        self.announcement("sea_preview_start", &labels.start_title, &lines)
    }

    fn reminder(&self) -> Announcement {
        let labels = self.labels;
        // Discord counts down: this message leaves on the last day.
        let left = if labels.locale == "fr" {
            "dans 24 h"
        } else {
            "in 24 h"
        };
        let mut lines = vec![
            fill_template(&labels.reminder_body, &[("date", left)]),
            String::new(),
        ];
        lines.extend(self.podium());
        self.announcement("sea_preview_reminder", &labels.reminder_title, &lines)
    }

    fn end(&self) -> Announcement {
        let mut lines = self.podium();
        let top_role = self.season.top_role_id.as_deref();
        let mut given: Vec<_> = self
            .season
            .rewards()
            .iter()
            .map(|prize| {
                let reward = self.reward(prize.role_id.as_deref(), prize.coins);
                format!("{} · {reward}", member(prize.target.rank))
            })
            .collect();
        // Unless the reward of the first one is this very role.
        let repeats = self
            .season
            .rewards()
            .iter()
            .any(|prize| prize.target.rank == 1 && prize.role_id.as_deref() == top_role);
        given.extend(
            top_role
                .filter(|_| !repeats)
                .map(|role| format!("{} · {}", member(1), self.role(role))),
        );
        if !given.is_empty() {
            lines.extend(heading(&self.labels.rewards_given_heading));
            lines.extend(given);
        }
        self.announcement("sea_preview_end", &self.labels.end_title, &lines)
    }

    /// Invented, down to the last rank that wins something.
    fn podium(&self) -> Vec<String> {
        let ranks = self.season.rewards().iter().map(|prize| prize.target.rank);
        let ranked = ranks.max().unwrap_or(0).max(PODIUM as i64);
        (1..=PODIUM as i64)
            .map(|rank| {
                let xp = self.number((ranked - rank + 1) * SAMPLE_GAP);
                let user = member(rank);
                fill_template(
                    &self.labels.end_line,
                    &[("rank", &rank.to_string()), ("user", &user), ("xp", &xp)],
                )
            })
            .collect()
    }

    fn announcement(&self, label: &str, title: &str, lines: &[String]) -> Announcement {
        let season = self.season;
        Announcement {
            label: text(label),
            title: fill_template(
                title,
                &[
                    ("number", &season.number.to_string()),
                    ("name", &season.name),
                ],
            ),
            parts: lines
                .join("\n")
                .split("**")
                .enumerate()
                .filter(|(_, text)| !text.is_empty())
                .map(|(at, text)| Part {
                    text: text.to_owned(),
                    is_bold: at % 2 == 1,
                })
                .collect(),
        }
    }

    fn reward(&self, role_id: Option<&str>, coins: i64) -> String {
        let role = role_id.map(|id| self.role(id));
        let coins = (coins > 0)
            .then(|| fill_template(&self.labels.reward_coins, &[("coins", &self.number(coins))]));
        [role, coins]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" + ")
    }

    fn role(&self, id: &str) -> String {
        format!("@{}", self.reader.roles.name(id))
    }

    fn last_day(&self) -> String {
        day(&self.season.end_date, &self.reader.zone)
    }

    fn number(&self, value: i64) -> String {
        grouped_number(value, &self.labels.locale)
    }
}

fn heading(title: &str) -> [String; 2] {
    [String::new(), format!("**{title}**")]
}

fn member(rank: i64) -> String {
    let name = text_with("sea_preview_member", &[("rank", &rank.to_string())]);
    format!("@{name}")
}

/// `template`, each `{key}` replaced by its value.
fn fill_template(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        })
}
