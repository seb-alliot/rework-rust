//! What the home of the console reads, all at once: what fails or takes too
//! long is missing, the rest shows.
use runique::prelude::*;

use administration_frame::visit::Visit;
use administration_moderation::community_sites;
use administration_supervision::{audit_log, bot_errors};
use base_web::response::Failure;
use tools::answers::route_answers::{query_in, read_answer};

const BYTES_PER_MEGABYTE: f64 = 1024.0 * 1024.0;

/// The bot as it is now.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub guild_count: i64,
    pub user_count: i64,
    /// In seconds.
    pub uptime: i64,
    memory_usage: Memory,
    average_shard_ping: i64,
    pub online_shard_count: i64,
    pub shard_count: i64,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Memory {
    /// All the process holds, in bytes.
    rss: f64,
    heap_used: f64,
    heap_total: f64,
}

impl Stats {
    /// What is used of its heap, in percent. Bun counts in `heapUsed` memory that
    /// isn't in `heapTotal`: above it, the share means nothing.
    pub fn heap_percent(&self) -> Option<i64> {
        let Memory {
            heap_used,
            heap_total,
            ..
        } = self.memory_usage;
        let is_share = heap_total > 0.0 && heap_used <= heap_total;
        is_share.then(|| (heap_used / heap_total * 100.0).round() as i64)
    }

    /// All the bot holds, in megabytes.
    pub fn memory_megabytes(&self) -> i64 {
        (self.memory_usage.rss / BYTES_PER_MEGABYTE).round() as i64
    }

    /// `None` until Discord answered once: the bot says `-1` then.
    pub fn ping(&self) -> Option<i64> {
        Some(self.average_shard_ping).filter(|ping| *ping >= 0)
    }

    pub fn shards_off(&self) -> i64 {
        self.shard_count - self.online_shard_count
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub member_count: i64,
    pub joined_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Servers {
    guilds: Vec<Server>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Billing {
    pub plans: Vec<Plan>,
    /// How many servers have each plan, by its key.
    pub counts: HashMap<String, i64>,
    pub subscriptions: i64,
    pub trials: i64,
    pub guilds: Vec<Customer>,
}

#[derive(Deserialize)]
pub struct Plan {
    pub key: String,
    pub name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Customer {
    pub id: String,
    pub name: Option<String>,
    pub access_expires_at: Option<DateTime<Utc>>,
    pub stripe_subscription_status: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ErrorGroups {
    groups: Vec<ErrorGroup>,
}

/// The same error of the bot, each time it came.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorGroup {
    pub message: String,
    pub count: i64,
    pub last_at: DateTime<Utc>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reports {
    reports: Vec<Report>,
}

/// Only counted.
#[derive(Deserialize)]
struct Report {}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Health {
    pub samples: Vec<Sample>,
    pub heap_trend_per_hour: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sample {
    /// In milliseconds.
    pub t: i64,
    pub heap_used: f64,
    pub rss: f64,
    pub average_ping: f64,
    pub cpu: f64,
    pub guilds: f64,
    pub online_shards: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Announcements {
    logs: Vec<Announcement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub title: String,
    pub color: String,
    pub username: Option<String>,
    pub sent_by: String,
    pub success_count: i64,
    pub fail_count: i64,
    pub total_targeted: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Journal {
    entries: Vec<Decision>,
}

/// What an administrator did.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub summary: String,
    pub outcome: String,
    pub created_at: DateTime<Utc>,
}

pub struct Answers {
    pub stats: Option<Stats>,
    pub servers: Option<Vec<Server>>,
    pub billing: Option<Billing>,
    pub errors: Vec<ErrorGroup>,
    pub open_reports: usize,
    pub health: Option<Health>,
    pub announcements: Vec<Announcement>,
    pub decisions: Vec<Decision>,
}

impl Answers {
    /// The health over the last `minutes`.
    pub async fn read(visit: &Visit, minutes: &str) -> Self {
        let health = format!("/api/admin/health/series?minutes={minutes}");
        let (stats, servers, billing, errors, reports, health, announcements, journal) = tokio::join!(
            visit.ask_bot("/api/admin/stats"),
            visit.ask_bot::<Servers>("/api/admin/guilds"),
            visit.ask_bot("/api/admin/billing"),
            errors(visit),
            open_reports(visit),
            visit.ask_bot(&health),
            visit.ask_bot::<Announcements>("/api/admin/broadcast?limit=4"),
            journal(visit),
        );
        Self {
            stats,
            servers: servers.map(|answer| answer.guilds),
            billing,
            errors: errors.unwrap_or_default().groups,
            open_reports: reports.unwrap_or_default().reports.len(),
            health,
            announcements: announcements.unwrap_or_default().logs,
            decisions: journal.unwrap_or_default().entries,
        }
    }
}

async fn errors(visit: &Visit) -> Option<ErrorGroups> {
    read_answer(async {
        let asked = query_in("/?view=groups")?;
        Ok::<_, Failure>(bot_errors::read(visit.engine(), visit.admin(), asked).await)
    })
    .await
}

async fn open_reports(visit: &Visit) -> Option<Reports> {
    read_answer(async {
        let asked = query_in("/?status=OPEN")?;
        let reports = community_sites::read_reports(visit.engine(), visit.signed_in(), asked);
        Ok::<_, Failure>(reports.await)
    })
    .await
}

async fn journal(visit: &Visit) -> Option<Journal> {
    read_answer(async {
        let asked = query_in("/?limit=6")?;
        Ok::<_, Failure>(audit_log::read(visit.engine(), visit.admin(), asked).await)
    })
    .await
}
