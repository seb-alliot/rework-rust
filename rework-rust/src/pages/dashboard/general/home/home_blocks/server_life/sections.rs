//! What each block shows, as its template reads it.
use runique::prelude::*;

use super::Around;
use crate::{cards::Card, layout::Item};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sections {
    pub(super) leveling: Option<Leveling>,
    pub(super) invites: Option<Invites>,
    pub(super) economy: Option<Economy>,
    pub(super) tickets: Option<Tickets>,
    pub(super) events: Option<Events>,
    pub(super) polls: Option<Polls>,
    pub(super) server_info: Option<ServerInfo>,
    pub(super) quick_guide: Option<QuickGuide>,
    pub(super) hosting: Option<Hosting>,
    pub(super) pulse: Option<Pulse>,
    pub(super) shield: Option<Shield>,
    pub(super) my_tasks: Option<MyTasks>,
    pub(super) boosts: Option<Boosts>,
    pub(super) climate: Option<Climate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Leveling {
    pub(super) enabled: bool,
    pub(super) ranked_members: i64,
    pub(super) average_level: Option<f64>,
    pub(super) active_members: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Invites {
    pub(super) active_codes: i64,
    pub(super) joined_recently: i64,
    pub(super) retention_percent: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Economy {
    pub(super) enabled: bool,
    pub(super) total_balance: f64,
    pub(super) players: i64,
    pub(super) active_players: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tickets {
    pub(super) open: i64,
    pub(super) claimed: i64,
    pub(super) closed_recently: i64,
}

#[derive(Deserialize)]
pub(super) struct Events {
    pub(super) upcoming: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Event {
    pub(super) title: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) status: String,
    pub(super) starts_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub(super) struct Polls {
    pub(super) open: Vec<Poll>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Poll {
    pub(super) title: String,
    pub(super) closes_at: Option<DateTime<Utc>>,
    pub(super) vote_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ServerInfo {
    pub(super) name: Option<String>,
    pub(super) member_count: Option<i64>,
    pub(super) boost_level: Option<i64>,
    pub(super) boost_count: Option<i64>,
    pub(super) owner_tag: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct QuickGuide {
    pub(super) bot_invited: bool,
    pub(super) logs_configured: bool,
    pub(super) tickets_configured: bool,
    pub(super) staff_roles_configured: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Hosting {
    pub(super) cpu_percent: Option<f64>,
    pub(super) memory_used_mb: f64,
    pub(super) memory_total_mb: f64,
    pub(super) latency_ms: i64,
    pub(super) uptime_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Pulse {
    pub(super) has_data: bool,
    pub(super) score: Option<i64>,
    pub(super) trend_delta: f64,
    pub(super) alert_count: i64,
    pub(super) history: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shield {
    pub(super) configured: bool,
    pub(super) jailed: i64,
    pub(super) jailed_recently: i64,
    pub(super) open_waves: i64,
    pub(super) pending_vision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MyTasks {
    pub(super) is_staff: bool,
    pub(super) open: i64,
    pub(super) overdue: i64,
    pub(super) next: Vec<Task>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Task {
    pub(super) title: String,
    pub(super) due_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boosts {
    pub(super) has_data: bool,
    pub(super) tier: Option<i64>,
    pub(super) boost_count: Option<i64>,
    pub(super) booster_count: Option<i64>,
    pub(super) delta: Option<i64>,
    pub(super) lost_recently: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Climate {
    pub(super) enabled: bool,
    pub(super) analyzed: i64,
    pub(super) toxic_percent: Option<f64>,
    pub(super) dominant_emotion: Option<String>,
    pub(super) history: Vec<f64>,
}

impl Sections {
    /// `None` for a block of another kind.
    pub fn card(&self, item: &Item, around: &Around<'_>) -> Option<Card> {
        Some(match item.id {
            "leveling" => self.leveling(around),
            "invites" => self.invites(around),
            "economy" => self.economy(around),
            "tickets" => self.tickets(around),
            "events" => self.events(item, around),
            "polls" => self.polls(item, around),
            "serverInfo" => self.server_info(around),
            "quickGuide" => self.quick_guide(around),
            "botHosting" => self.hosting(),
            "pulse" => self.pulse(around),
            "shield" => self.shield(around),
            "myTasks" => self.my_tasks(item, around),
            "boosts" => self.boosts(around),
            "climate" => self.climate(around),
            _ => return None,
        })
    }
}
