//! Everything that happened to the member, the latest first, by month:
//! `/members/{id}/timeline`. htmx adds the page after under it, and
//! `member_sheet.js` groups its months.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{Asked, TIMELINE};
use guild_members::member_file::member_profile;
use page_planning::clock::month_and_year;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, query_in, read_answer},
    figures::measures::PageTab,
    page::{
        member_visit::Visit,
        page_links::{link_to, query_of},
    },
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::text,
    },
};

/// The categories: their name, their text and the icon of their events.
const CATEGORIES: [(&str, &str, &str); 5] = [
    ("membership", "mp_cat_membership", "log-in"),
    ("moderation", "mp_cat_moderation", "shield"),
    ("support", "mp_cat_support", "message-square"),
    ("community", "mp_cat_community", "sparkles"),
    ("changes", "mp_cat_changes", "pen"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    items: Vec<Event>,
    next_before: Option<String>,
}

#[derive(Deserialize)]
struct Event {
    category: String,
    at: DateTime<Utc>,
    title: String,
    description: Option<String>,
    actor: Option<Actor>,
    link: Option<String>,
    tone: String,
}

#[derive(Deserialize)]
struct Actor {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
pub struct Timeline {
    filters: Vec<PageTab>,
    has_failed: bool,
    months: Vec<Month>,
    /// The address of the events before these; this one when they can't be read.
    next: Option<String>,
}

#[derive(Serialize)]
struct Month {
    /// `2026-12`: the page after may start in the same month.
    key: String,
    name: String,
    events: Vec<ShownEvent>,
}

#[derive(Serialize)]
struct ShownEvent {
    icon: &'static str,
    tone: &'static str,
    title: String,
    href: Option<String>,
    description: Option<String>,
    date: LocalDate,
    actor: Option<ShownActor>,
}

#[derive(Serialize)]
struct ShownActor {
    name: String,
    href: Option<String>,
}

impl Timeline {
    pub async fn ask(visit: &Visit, user_id: &str, asked: &Asked, here: &str, zone: &Tz) -> Self {
        let category = CATEGORIES
            .iter()
            .map(|(name, ..)| *name)
            .find(|name| asked.category.as_deref() == Some(*name))
            .unwrap_or_default();
        let before = asked.before.as_deref().unwrap_or_default();
        let sent = query_of(&[("before", before), ("categories", category)]);
        let answer = read_answer::<Answer>(async {
            let path = format!("/members/{user_id}/timeline{sent}");
            member_profile::read_timeline(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", user_id)?,
                query_in(&path)?,
            )
            .await
        })
        .await;
        let address = |category: &str, before: &str| {
            let picked = [
                ("section", TIMELINE),
                ("category", category),
                ("before", before),
            ];
            format!("{here}{}", query_of(&picked))
        };
        let all = std::iter::once(("", "mp_cat_all"));
        let known = CATEGORIES.iter().map(|(name, label, _)| (*name, *label));
        Self {
            filters: all
                .chain(known)
                .map(|(name, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: address(name, ""),
                    active: name == category,
                })
                .collect(),
            has_failed: answer.is_none(),
            next: match &answer {
                Some(answer) => answer.next_before.as_deref(),
                None => Some(before),
            }
            .map(|before| address(category, before)),
            months: answer
                .map(|answer| by_month(answer.items, visit.guild_id(), zone))
                .unwrap_or_default(),
        }
    }
}

fn by_month(events: Vec<Event>, guild_id: &str, zone: &Tz) -> Vec<Month> {
    let mut months: Vec<Month> = Vec::new();
    for event in events {
        let day = event.at.with_timezone(zone).date_naive();
        let key = day.format("%Y-%m").to_string();
        let shown = event.shown(guild_id, zone);
        match months.last_mut() {
            Some(month) if month.key == key => month.events.push(shown),
            _ => months.push(Month {
                key,
                name: month_and_year(day),
                events: vec![shown],
            }),
        }
    }
    months
}

impl Event {
    fn shown(self, guild_id: &str, zone: &Tz) -> ShownEvent {
        ShownEvent {
            icon: CATEGORIES
                .iter()
                .find(|(name, ..)| *name == self.category)
                .map_or("history", |(.., icon)| *icon),
            tone: match self.tone.as_str() {
                "info" => "info",
                "success" => "success",
                "warning" => "warning",
                "danger" => "danger",
                _ => "neutral",
            },
            title: self.title,
            href: self.link.map(|link| link_to(guild_id, &link)),
            description: self.description.filter(|said| !said.is_empty()),
            date: LocalDate::of(&self.at, Written::Moment, zone),
            actor: self.actor.and_then(|actor| {
                Some(ShownActor {
                    name: actor.name.filter(|name| !name.is_empty())?,
                    href: actor
                        .id
                        .map(|id| link_to(guild_id, &format!("/members/{id}"))),
                })
            }),
        }
    }
}
