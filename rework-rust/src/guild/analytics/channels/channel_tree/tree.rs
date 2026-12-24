//! The channels under their category, each with its figures.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{
    Activity, activity, authors, by_channel,
    channel_kinds::{categories, channels_inside, is_text, is_voice, kind_name},
    last_days,
};
use crate::reading::periods::Range;
use base::discord::server_content::server::{Channel, Server};

/// A category with its channels, as the page shows it.
pub(crate) struct Branch {
    pub id: Option<String>,
    pub name: Option<String>,
    pub now: Activity,
    pub before: Activity,
    /// The members of each channel together: one active in two counts twice.
    authors: i64,
    pub channels: Vec<Value>,
}

impl Branch {
    pub(super) fn shown(self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "messages": self.now.messages,
            "voiceMinutes": self.now.voice_minutes,
            "prevMessages": self.before.messages,
            "prevVoiceMinutes": self.before.voice_minutes,
            "authors": self.authors,
            "channels": self.channels,
        })
    }
}

pub(crate) struct Tree {
    pub(super) total: Activity,
    pub(super) gone: Activity,
    /// Only those that hold a channel; the channels without a category first.
    pub branches: Vec<Branch>,
}

impl Tree {
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        server: &Server,
        range: &Range,
    ) -> Result<Self, DbErr> {
        let listed: Vec<&str> = server
            .channels
            .iter()
            .filter(|channel| is_text(channel) || is_voice(channel))
            .map(|channel| channel.id.as_str())
            .collect();
        let (now, before, authors, last) = tokio::try_join!(
            activity(db, guild_id, range.keys()),
            activity(db, guild_id, range.previous_keys()),
            authors(db, guild_id, range.keys()),
            last_days(db, guild_id, &listed),
        )?;
        let (now, gone) = by_channel(server, &now);
        let (before, _) = by_channel(server, &before);
        let mut total = gone;
        for activity in now.values() {
            total.add(*activity);
        }

        let branch = |category: Option<&Channel>| {
            let mut branch = Branch {
                id: category.map(|category| category.id.clone()),
                name: category.map(|category| category.name.clone()),
                now: Activity::default(),
                before: Activity::default(),
                authors: 0,
                channels: Vec::new(),
            };
            for channel in channels_inside(server, category.map(|category| category.id.as_str())) {
                let id = channel.id.as_str();
                let now = now.get(id).copied().unwrap_or_default();
                let before = before.get(id).copied().unwrap_or_default();
                let authors = authors.get(id).copied().unwrap_or(0);
                branch.now.add(now);
                branch.before.add(before);
                branch.authors += authors;
                branch.channels.push(json!({
                    "id": id,
                    "name": channel.name,
                    "kind": kind_name(channel),
                    "messages": now.messages,
                    "voiceMinutes": now.voice_minutes,
                    "prevMessages": before.messages,
                    "prevVoiceMinutes": before.voice_minutes,
                    "authors": authors,
                    "lastActiveDate": last.get(id),
                }));
            }
            branch
        };
        let branches = std::iter::once(None)
            .chain(categories(server).into_iter().map(Some))
            .map(branch)
            .filter(|branch| !branch.channels.is_empty())
            .collect();
        Ok(Self {
            total,
            gone,
            branches,
        })
    }
}
