//! Sending a notification to a member: in their inbox of the dashboard, and
//! as a private message the bot sends from its queue.
//!
//! A mandatory or urgent kind leaves at once, and only the bot can write to a
//! member on Discord: it is asked to. Should it not answer, the message joins
//! the queue and leaves when the bot is back.
use reqwest::Url;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base_bot::told::{live_updates, notifications::deliver};
use base_discord::Refusal;
use base_settings::SETTINGS;
use entities_settings::notification_preference as preference;
use guild_core::user::access::staffed;

pub use super::kinds::{ACCOUNTS_LINKED, ACCOUNTS_UNLINKED, Kind, Severity, TASK_ASSIGNED};
use super::{
    direct_message, inbox,
    queue::{Leaving, queue},
};

#[derive(Clone)]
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

/// A button of a private message, which the bot answers.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DmButton {
    pub custom_id: String,
    pub label: String,
    /// `SUCCESS`, `DANGER`, `PRIMARY` or `SECONDARY`.
    pub style: &'static str,
}

/// How a notice leaves when it isn't the usual way.
#[derive(Default)]
pub struct Ways<'a> {
    /// An unread notification of the same key is written again and counted once more,
    /// instead of another one.
    pub group_key: Option<&'a str>,
    /// The server turned the private messages of the module off.
    pub without_dm: bool,
    /// The message then leaves at once, on its own.
    pub buttons: Vec<DmButton>,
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
        let chosen = search!(preference::Entity => UserId eq user_id, Category eq category)
            .first(db)
            .await?;
        Ok(chosen.map_or(Self::USUAL, |chosen| Self {
            dashboard: chosen.dashboard,
            dm: chosen.dm,
            digest: chosen.digest,
        }))
    }
}

/// A private message, as the queue keeps it and as the bot sends it.
pub(super) struct PrivateMessage {
    pub(super) user_id: String,
    pub(super) guild_id: String,
    pub(super) kind: &'static Kind,
    pub(super) title: String,
    pub(super) message: String,
    pub(super) severity: Severity,
    pub(super) link: Option<String>,
    pub(super) buttons: Vec<DmButton>,
}

/// Writes the notification where the member asked to read its family; a
/// mandatory one doesn't ask. The inbox is kept for the staff only: the others
/// have no dashboard to read it.
pub async fn send(db: &ADb, notice: Notice<'_>) -> Result<(), DbErr> {
    send_by(db, notice, Ways::default()).await
}

/// [`send`] once the write it tells about is done: a failure is only logged.
pub async fn send_or_log(db: &ADb, notice: Notice<'_>, ways: Ways<'_>) {
    let kind = notice.kind.name;
    if let Err(error) = send_by(db, notice, ways).await {
        tracing::warn!(%error, kind, "notification non écrite");
    }
}

/// The same notice to several people, whoever its `user_id` names; each of them once.
pub async fn send_to_each<'a>(
    db: &ADb,
    user_ids: impl IntoIterator<Item = &'a str>,
    notice: &Notice<'a>,
    ways: impl Fn() -> Ways<'a>,
) {
    let mut told = HashSet::new();
    for user_id in user_ids {
        if told.insert(user_id) {
            let notice = Notice {
                user_id,
                ..notice.clone()
            };
            send_or_log(db, notice, ways()).await;
        }
    }
}

/// [`send`] of a mandatory kind, awaited: whether the member got it in private. The
/// bot, asked to write by [`send`], doesn't say.
pub async fn send_and_see(db: &ADb, notice: Notice<'_>) -> Result<bool, DbErr> {
    let addressed = written(db, notice, Ways::default()).await?;
    Ok(match addressed {
        Some((message, _)) => direct_message::write_to_member(db, &message).await,
        None => false,
    })
}

/// [`send_and_see`] by other `ways` than the usual ones, with why Discord refused.
pub async fn send_or_why(
    db: &ADb,
    notice: Notice<'_>,
    ways: Ways<'_>,
) -> Result<Result<(), Refusal>, DbErr> {
    Ok(match written(db, notice, ways).await? {
        Some((message, _)) => direct_message::write_or_why(db, &message).await,
        None => Ok(()),
    })
}

/// [`send`] by other `ways` than the usual ones.
pub async fn send_by(db: &ADb, notice: Notice<'_>, ways: Ways<'_>) -> Result<(), DbErr> {
    let Some((message, is_summarised)) = written(db, notice, ways).await? else {
        return Ok(());
    };
    let kind = message.kind;
    if is_summarised {
        return queue(db, &message, Leaving::WithSummary).await;
    }
    if kind.mandatory || kind.urgent || !message.buttons.is_empty() {
        send_at_once(db.clone(), message);
        return Ok(());
    }
    queue(db, &message, Leaving::Grouped).await
}

/// Writes `notice` in the inbox, and gives the private message to send, if the member
/// wants one, with whether it waits for the daily summary.
async fn written(
    db: &ADb,
    notice: Notice<'_>,
    ways: Ways<'_>,
) -> Result<Option<(PrivateMessage, bool)>, DbErr> {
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
        inbox::write(db, &notice, ways.group_key).await?;
        live_updates::tell_pages(notice.guild_id, live_updates::NOTIFICATIONS);
    }
    if ways.without_dm || !channels.dm {
        return Ok(None);
    }

    // Outside the staff, only a whole address leads somewhere.
    let link = notice
        .link
        .filter(|link| is_staff || kind.opens_to_all || is_whole_address(link))
        .and_then(|link| dashboard_link(link, notice.guild_id));
    let message = PrivateMessage {
        user_id: notice.user_id.to_string(),
        guild_id: notice.guild_id.to_string(),
        kind,
        title: notice.title.to_string(),
        message: notice.message.to_string(),
        severity: notice.severity,
        link,
        buttons: ways.buttons,
    };
    Ok(Some((message, channels.digest && !kind.mandatory)))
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
            "buttons": message.buttons,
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
