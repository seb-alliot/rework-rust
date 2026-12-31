//! A report just sent: whether it is taken, what it is written as, and what follows.
// Bot: reportService.ts, `createMemberReport`.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::prelude::*;

use discord_shared::{calls::Call, turns::wait_for_turn};
use entities_protection::{report_incident, report_reporter_flag as flag};
use guild_core::network::data_server_of;

use super::{
    incident::{self, Written},
    is_trusted, published, settings,
};

/// What a member reports.
pub struct NewReport<'a> {
    pub target_id: &'a str,
    /// As it was typed.
    pub reason: &'a str,
    /// As it was chosen; a message has its own.
    pub category: Option<String>,
    /// Only a trusted member may ask for these two.
    pub is_urgent: bool,
    pub is_preventive: bool,
    /// The channel and the message, when it is about one.
    pub place: Option<(&'a str, &'a str)>,
    /// What the message says.
    pub content: Option<String>,
}

pub struct Sent {
    /// Whether an incident was already open against the member.
    pub has_joined: bool,
    /// Whether the member was silenced until the staff decides.
    pub is_silenced: bool,
}

pub enum NotSent {
    Off,
    NoChannel,
    Oneself,
    Blocked,
    TooSoon { seconds: u64 },
    Broken(DbErr),
}

impl From<DbErr> for NotSent {
    fn from(error: DbErr) -> Self {
        Self::Broken(error)
    }
}

pub async fn send(call: &Call, guild_id: &str, mut report: NewReport<'_>) -> Result<Sent, NotSent> {
    let db = &call.engine.db;
    let reporter_id = call.user_id.as_str();
    let settings = settings(db, guild_id).await?;
    let settings = settings.filter(|settings| settings.reports_enabled);
    let settings = settings.ok_or(NotSent::Off)?;
    let channel_id = settings.reports_channel_id.as_deref();
    let channel_id = channel_id.filter(|id| !id.is_empty());
    let channel_id = channel_id.ok_or(NotSent::NoChannel)?;
    if report.target_id == reporter_id {
        return Err(NotSent::Oneself);
    }
    let data_id = data_server_of(db, guild_id, report_incident::Entity).await;
    let blocked = search!(flag::Entity =>
        GuildId eq data_id.as_str(), UserId eq reporter_id, Blocked eq true)
    .count(db)
    .await?;
    if blocked > 0 {
        return Err(NotSent::Blocked);
    }
    let wait = u64::try_from(settings.reports_cooldown_sec).unwrap_or_default();
    begin_wait(&format!("{guild_id}:{reporter_id}"), wait)
        .map_err(|seconds| NotSent::TooSoon { seconds })?;

    // The form isn't believed: it may have been opened before the role was taken back.
    let is_trusted = is_trusted(call, &settings);
    report.is_preventive &= is_trusted;
    report.is_urgent = report.is_preventive || (is_trusted && report.is_urgent);

    // Two reports sent together would each open an incident, or each post its message.
    let _turn = wait_for_turn(format!("report:{data_id}:{}", report.target_id)).await;
    let Written {
        mut incident,
        report: written,
        has_joined,
    } = incident::write(db, &data_id, reporter_id, &settings, &report).await?;
    let is_silenced = report.is_preventive
        && incident.preventive_sanction_id.is_none()
        && incident::silence(call, guild_id, &mut incident, &written.reason).await;

    let publication = published::Publication {
        db,
        guild_id,
        channel_id,
        settings: &settings,
        incident: &incident,
        report: &written,
        lang: call.lang,
    };
    if let Err(error) = publication.publish().await {
        let id = &incident.id;
        tracing::error!(?error, guild_id, id, "incident de signalement non publié");
    }
    Ok(Sent {
        has_joined,
        is_silenced,
    })
}

/// Begins the wait of `seconds` between two reports of a member; what is left of the one
/// before, when it isn't over.
fn begin_wait(name: &str, seconds: u64) -> Result<(), u64> {
    /// When each last reported, and what they had to wait then.
    static LAST: LazyLock<Mutex<HashMap<String, (Instant, Duration)>>> =
        LazyLock::new(Mutex::default);

    let wait = Duration::from_secs(seconds);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let left = last
        .get(name)
        .and_then(|(at, _)| wait.checked_sub(at.elapsed()))
        .filter(|left| !left.is_zero());
    if let Some(left) = left {
        return Err(left.as_secs_f64().ceil() as u64);
    }
    last.retain(|_, (at, wait)| at.elapsed() < *wait);
    last.insert(name.to_string(), (Instant::now(), wait));
    Ok(())
}
