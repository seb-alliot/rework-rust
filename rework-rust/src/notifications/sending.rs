//! Sending a notification to a member: in their inbox of the dashboard, and
//! as a private message the bot sends from its queue.
//!
//! A mandatory or urgent kind leaves at once, and only the bot can write to a
//! member on Discord: it is asked to. Should it not answer, the message joins
//! the queue and leaves when the bot is back.
use chrono::TimeDelta;
use reqwest::Url;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base_bot::told::{live_updates, notifications::deliver};
use base_database::db::now;
use base_settings::SETTINGS;
use entities_settings::{
    notification, notification_dm as queued, notification_preference as preference,
};
use guild_core::user::access::staffed;

/// A kind of notification and its family (`NOTIFICATION_KINDS` of
/// `packages/contracts`).
pub struct Kind {
    name: &'static str,
    category: &'static str,
    /// About the member themselves: sent whatever they chose for the family.
    mandatory: bool,
    /// Leaves at once, neither grouped nor kept for the daily summary.
    urgent: bool,
}

pub const TASK_ASSIGNED: Kind = Kind {
    name: "planning.task_assigned",
    category: "planning",
    mandatory: false,
    urgent: false,
};
pub const ACCOUNTS_LINKED: Kind = Kind {
    name: "security.alt_linked",
    category: "security",
    mandatory: true,
    urgent: false,
};
pub const ACCOUNTS_UNLINKED: Kind = Kind {
    name: "security.alt_unlinked",
    category: "security",
    mandatory: true,
    urgent: false,
};

/// How a notification shows: its colour and its emoji.
#[derive(Clone, Copy)]
pub enum Severity {
    Info,
    Success,
    Warning,
}

impl Severity {
    fn name(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "SUCCESS",
            Self::Warning => "WARNING",
        }
    }
}

/// Messages sent close together leave as one: each waits this long for others.
const GROUPED_WITHIN: TimeDelta = TimeDelta::minutes(1);
/// When the daily summary leaves, in UTC.
const SUMMARY_HOUR: u32 = 8;

pub struct Notice<'a> {
    pub guild_id: &'a str,
    /// Who it is for.
    pub user_id: &'a str,
    pub kind: &'static Kind,
    pub title: &'a str,
    pub message: &'a str,
    pub severity: Severity,
    /// A page of the dashboard (`/planning`), or a whole address.
    pub link: Option<&'a str>,
    /// Who caused it.
    pub actor_id: Option<&'a str>,
    pub data: Option<Value>,
}

/// Where the member reads the notifications of a family.
struct Channels {
    dashboard: bool,
    dm: bool,
    /// One private message a day instead of one each.
    digest: bool,
}

impl Channels {
    /// Without a choice: the dashboard and a private message.
    const USUAL: Self = Self {
        dashboard: true,
        dm: true,
        digest: false,
    };

    async fn chosen(db: &ADb, user_id: &str, category: &str) -> Result<Self, DbErr> {
        let chosen = preference::Entity::find_by_id((user_id.to_string(), category.to_string()))
            .one(db)
            .await?;
        Ok(chosen.map_or(Self::USUAL, |chosen| Self {
            dashboard: chosen.dashboard,
            dm: chosen.dm,
            digest: chosen.digest,
        }))
    }
}

/// A private message, as the queue keeps it and as the bot sends it.
struct PrivateMessage {
    user_id: String,
    guild_id: String,
    kind: &'static Kind,
    title: String,
    message: String,
    severity: Severity,
    link: Option<String>,
}

/// Writes the notification where the member asked to read its family; a
/// mandatory one doesn't ask. The inbox is kept for the staff only: the others
/// have no dashboard to read it.
pub async fn send(db: &ADb, notice: Notice<'_>) -> Result<(), DbErr> {
    let kind = notice.kind;
    let category = kind.category;
    let channels = async {
        if kind.mandatory {
            return Ok(Channels::USUAL);
        }
        Channels::chosen(db, notice.user_id, category).await
    };
    let servers = [notice.guild_id];
    let (channels, staffed) = tokio::try_join!(channels, staffed(db, notice.user_id, &servers))?;
    let is_staff = !staffed.is_empty();

    if is_staff && channels.dashboard {
        notification::ActiveModel {
            guild_id: Set(notice.guild_id.to_string()),
            user_id: Set(notice.user_id.to_string()),
            kind: Set(notice.kind.name.to_string()),
            category: Set(category.to_string()),
            title: Set(notice.title.to_string()),
            message: Set(notice.message.to_string()),
            notification_type: Set(notice.severity.name().to_string()),
            link: Set(notice.link.map(str::to_string)),
            actor_id: Set(notice.actor_id.map(str::to_string)),
            data: Set(notice.data.clone()),
            ..Default::default()
        }
        .insert(db)
        .await?;
        live_updates::tell_pages(notice.guild_id, live_updates::NOTIFICATIONS);
    }
    if !channels.dm {
        return Ok(());
    }

    // Outside the staff, only a whole address leads somewhere.
    let link = notice
        .link
        .filter(|link| is_staff || is_whole_address(link))
        .and_then(|link| dashboard_link(link, notice.guild_id));
    let message = PrivateMessage {
        user_id: notice.user_id.to_string(),
        guild_id: notice.guild_id.to_string(),
        kind,
        title: notice.title.to_string(),
        message: notice.message.to_string(),
        severity: notice.severity,
        link,
    };
    let is_summarised = channels.digest && !kind.mandatory;
    if is_summarised {
        return queue(db, &message, Leaving::WithSummary).await;
    }
    if kind.mandatory || kind.urgent {
        send_at_once(db.clone(), message);
        return Ok(());
    }
    queue(db, &message, Leaving::Grouped).await
}

/// When a queued message leaves.
enum Leaving {
    /// With those sent within the same minute.
    Grouped,
    /// In the member's daily summary.
    WithSummary,
    /// At the bot's next pass.
    AsSoonAsPossible,
}

async fn queue(db: &ADb, message: &PrivateMessage, leaving: Leaving) -> Result<(), DbErr> {
    let at = now();
    let send_after = match leaving {
        Leaving::WithSummary => next_summary(at),
        Leaving::AsSoonAsPossible => at,
        Leaving::Grouped => {
            // Joins the messages already waiting, to leave with them.
            let waiting = queued::Entity::find()
                .select_only()
                .column(queued::Column::SendAfter)
                .filter(queued::Column::UserId.eq(message.user_id.as_str()))
                .filter(queued::Column::Digest.eq(false))
                .filter(queued::Column::ClaimedAt.is_null())
                .order_by_asc(queued::Column::SendAfter)
                .into_tuple::<NaiveDateTime>()
                .one(db)
                .await?;
            waiting.unwrap_or(at + GROUPED_WITHIN)
        }
    };
    queued::ActiveModel {
        user_id: Set(message.user_id.clone()),
        guild_id: Set(message.guild_id.clone()),
        kind: Set(message.kind.name.to_string()),
        category: Set(message.kind.category.to_string()),
        title: Set(message.title.clone()),
        message: Set(message.message.clone()),
        severity: Set(message.severity.name().to_string()),
        link: Set(message.link.clone()),
        digest: Set(matches!(leaving, Leaving::WithSummary)),
        send_after: Set(send_after),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Asks the bot to write to the member now, without waiting for it: the
/// notification is already saved. A bot that doesn't answer finds the message
/// in the queue when it is back.
fn send_at_once(db: ADb, message: PrivateMessage) {
    tokio::spawn(async move {
        let sent = json!({
            "guildId": message.guild_id,
            "userId": message.user_id,
            "kind": message.kind.name,
            "title": message.title,
            "message": message.message,
            "severity": message.severity.name(),
            "link": message.link,
        });
        let Err(why) = deliver(&sent).await else {
            return;
        };
        tracing::warn!(why, "message privé non envoyé par le bot, mis en file");
        if let Err(error) = queue(&db, &message, Leaving::AsSoonAsPossible).await {
            tracing::warn!(%error, "message privé perdu");
        }
    });
}

fn is_whole_address(link: &str) -> bool {
    link.starts_with("http://") || link.starts_with("https://")
}

/// The address of `link`, opened on the server. A whole address is kept as it
/// is.
fn dashboard_link(link: &str, guild_id: &str) -> Option<String> {
    if is_whole_address(link) {
        return Some(link.to_string());
    }
    let dashboard = Url::parse(&format!("{}/", SETTINGS.dashboard_url)).ok()?;
    let mut page = dashboard.join(link).ok()?;
    let others: Vec<(String, String)> = page
        .query_pairs()
        .filter(|(name, _)| name != "guild")
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    page.query_pairs_mut()
        .clear()
        .extend_pairs(others)
        .append_pair("guild", guild_id);
    Some(page.into())
}

/// The next time the daily summary leaves after `at`.
fn next_summary(at: NaiveDateTime) -> NaiveDateTime {
    let today = at.date().and_hms_opt(SUMMARY_HOUR, 0, 0).unwrap_or(at);
    if today > at {
        today
    } else {
        today + TimeDelta::days(1)
    }
}
