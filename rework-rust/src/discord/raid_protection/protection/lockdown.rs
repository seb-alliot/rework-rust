//! `/protection lockdown`: closes a channel, a category or the whole server, and opens
//! them again.
use runique::prelude::tracing;

use super::Asked;
use crate::{
    lockdown::{Closing, Opening, Place, can_be_closed, closed_ids},
    refused,
};
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::server::{Channel, kind},
};
use discord_shared::{failures::Failed, panels::SUCCESS};

const YELLOW: u32 = 0xfee75c;

/// What the command is about, and how it is named in the answer.
struct Aim<'a> {
    at: At<'a>,
    label: String,
}

enum At<'a> {
    Server,
    Category(String),
    Channel(&'a Channel),
}

impl Asked<'_> {
    /// The channel chosen, else the one the command is typed in; the parent of a thread.
    fn aimed_channel(&self) -> Option<String> {
        let Some(chosen) = self.call.channel("channel") else {
            return self.call.channel_ids.last().cloned();
        };
        if chosen.kind.is_thread() {
            chosen.parent_id.map(|id| id.to_string())
        } else {
            Some(chosen.id.to_string())
        }
    }

    /// Where to act, or why it can't be there. A category chosen stands for its channels,
    /// which stop following it once changed one by one.
    fn aim<'a>(&self, place: &'a Place) -> Result<Aim<'a>, String> {
        let scope = self.call.text("scope").unwrap_or("channel");
        if scope == "server" {
            return Ok(Aim {
                at: At::Server,
                label: self.said("target_server", &[]),
            });
        }
        let aimed = self.aimed_channel();
        let channel = aimed.and_then(|id| place.server.channel(&id));
        let channel = channel.ok_or_else(|| self.said("target_unknown", &[]))?;
        let category = if channel.kind == kind::CATEGORY {
            Some(channel.id.as_str())
        } else if scope == "category" {
            let category = channel.parent_id();
            Some(category.ok_or_else(|| self.said("target_no_category", &[]))?)
        } else {
            None
        };
        if let Some(id) = category {
            let label = self.said("target_category", &[("category", &format!("<#{id}>"))]);
            let at = At::Category(id.to_string());
            return Ok(Aim { at, label });
        }
        if !can_be_closed(channel) {
            return Err(self.said("target_not_lockable", &[]));
        }
        Ok(Aim {
            at: At::Channel(channel),
            label: format!("<#{}>", channel.id),
        })
    }

    /// `prot_{what}` with its count, empty for none.
    fn counted(&self, what: &str, count: usize) -> String {
        if count == 0 {
            return String::new();
        }
        self.said(what, &[("count", &count.to_string())])
    }

    pub async fn lock_down(&self) -> Result<Embed, Failed> {
        let db = &self.call.engine.db;
        let place = Place::read(self.guild_id).await.map_err(refused)?;
        let aim = match self.aim(&place) {
            Ok(aim) => aim,
            Err(why) => return Ok(self.not_done("lockdown_failed_title", why).await),
        };
        // Of many channels, the private ones stay open: the staff talks there.
        let all = place.server.channels.iter();
        let is_public =
            |channel: &&Channel| can_be_closed(channel) && place.server.is_open(channel);
        let channels: Vec<&Channel> = match &aim.at {
            At::Server => all.filter(is_public).collect(),
            At::Category(id) => all
                .filter(|channel| channel.parent_id() == Some(id.as_str()))
                .filter(is_public)
                .collect(),
            At::Channel(channel) => vec![*channel],
        };

        let closed = closed_ids(db, self.guild_id).await?;
        let reason = self.call.text("reason");
        let user_id = self.call.user_id.as_str();
        let (mut done, mut already, mut failed) = (0, 0, 0);
        for channel in &channels {
            let closing = if closed.contains(&channel.id) {
                Closing::Already
            } else {
                place.close(db, channel, user_id, reason).await?
            };
            match closing {
                Closing::Closed => done += 1,
                Closing::Already => already += 1,
                Closing::Failed => failed += 1,
            }
        }
        if let [channel] = channels.as_slice()
            && done == 1
        {
            let why = match reason.filter(|reason| !reason.is_empty()) {
                Some(reason) => self.said("locked_reason", &[("reason", reason)]),
                None => self.said("locked_no_reason", &[]),
            };
            self.announce(channel, YELLOW, "locked_title", Some(why))
                .await;
        }

        let count = done.to_string();
        let values = [("count", count.as_str()), ("target", aim.label.as_str())];
        let mut lines = vec![
            self.said("lock_done", &values),
            self.counted("lock_already", already),
            self.counted("lock_failed", failed),
            self.said("lock_admins_note", &[]),
        ];
        lines.retain(|line| !line.is_empty());
        Ok(self.done("lock_on_title", lines.join("\n")).await)
    }

    pub async fn open_again(&self) -> Result<Embed, Failed> {
        let db = &self.call.engine.db;
        let place = Place::read(self.guild_id).await.map_err(refused)?;
        let aim = match self.aim(&place) {
            Ok(aim) => aim,
            Err(why) => return Ok(self.not_done("lockdown_failed_title", why).await),
        };
        let mut closed = closed_ids(db, self.guild_id).await?;
        // The private channels too: one of them may have been closed alone.
        closed.retain(|id| match &aim.at {
            At::Server => true,
            At::Category(category) => {
                let channel = place.server.channel(id);
                channel.and_then(Channel::parent_id) == Some(category.as_str())
            }
            At::Channel(channel) => channel.id == *id,
        });
        if closed.is_empty() {
            let why = self.said("unlock_nothing", &[("target", &aim.label)]);
            return Ok(self.not_done("unlock_nothing_title", why).await);
        }

        let (mut done, mut gone, mut failed) = (0, 0, 0);
        for channel_id in &closed {
            match place.open(db, channel_id).await? {
                Opening::Opened => done += 1,
                Opening::Gone => gone += 1,
                Opening::Failed => failed += 1,
            }
        }
        if let [channel_id] = closed.as_slice()
            && done == 1
            && let Some(channel) = place.server.channel(channel_id)
        {
            self.announce(channel, SUCCESS, "unlocked_title", None)
                .await;
        }

        let mut lines = vec![
            self.said("unlock_done", &[("count", &done.to_string())]),
            self.counted("unlock_gone", gone),
            self.counted("unlock_failed", failed),
        ];
        lines.retain(|line| !line.is_empty());
        Ok(self.done("lock_off_title", lines.join("\n")).await)
    }

    /// Tells the channel itself, unless asked to be silent.
    async fn announce(&self, channel: &Channel, color: u32, title: &str, why: Option<String>) {
        if self.call.boolean("silent").unwrap_or(false) || !channel.takes_messages() {
            return;
        }
        let embed = Embed {
            title: self.said(title, &[]),
            color,
            description: why,
            ..Embed::default()
        };
        if let Err(error) = post(&channel.id, &Message::embed(embed)).await {
            tracing::debug!(%error, channel_id = channel.id, "verrouillage non annoncé");
        }
    }
}
