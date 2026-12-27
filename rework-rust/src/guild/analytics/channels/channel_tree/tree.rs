//! The channels under their category, each with its figures.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Activity, activity, authors, by_channel,
    channel_kinds::{ChannelsById, categories, channels_inside, is_text, is_voice, kind_name},
    last_days,
};
use crate::reading::periods::Range;
use base_discord::server_content::server::{Channel, Server};

/// A category with its channels.
pub(crate) struct Branch<'a> {
    pub id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub now: Activity,
    pub before: Activity,
    /// The members of each channel together: one active in two counts twice.
    authors: i64,
    pub channels: Vec<ChannelOfTree<'a>>,
}

/// The same as the page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryOfTree<'a> {
    pub id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub messages: i64,
    pub voice_minutes: i64,
    pub prev_messages: i64,
    pub prev_voice_minutes: i64,
    pub authors: i64,
    pub channels: Vec<ChannelOfTree<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelOfTree<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: &'static str,
    pub messages: i64,
    pub voice_minutes: i64,
    pub prev_messages: i64,
    pub prev_voice_minutes: i64,
    pub authors: i64,
    pub last_active_date: Option<String>,
}

impl<'a> Branch<'a> {
    pub(super) fn shown(self) -> CategoryOfTree<'a> {
        CategoryOfTree {
            id: self.id,
            name: self.name,
            messages: self.now.messages,
            voice_minutes: self.now.voice_minutes,
            prev_messages: self.before.messages,
            prev_voice_minutes: self.before.voice_minutes,
            authors: self.authors,
            channels: self.channels,
        }
    }
}

pub(crate) struct Tree<'a> {
    pub(super) total: Activity,
    pub(super) gone: Activity,
    /// Only those that hold a channel; the channels without a category first.
    pub branches: Vec<Branch<'a>>,
}

impl<'a> Tree<'a> {
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        server: &'a Server,
        range: &Range,
    ) -> Result<Self, DbErr> {
        let listed: Vec<&str> = server
            .channels
            .iter()
            .filter(|channel| is_text(channel) || is_voice(channel))
            .map(|channel| channel.id.as_str())
            .collect();
        let (now, before, authors, mut last) = tokio::try_join!(
            activity(db, guild_id, range.keys()),
            activity(db, guild_id, range.previous_keys()),
            authors(db, guild_id, range.keys()),
            last_days(db, guild_id, &listed),
        )?;
        let known = ChannelsById::of(server);
        let (now, gone) = by_channel(&known, &now);
        let (before, _) = by_channel(&known, &before);
        let mut total = gone;
        for activity in now.values() {
            total.add(*activity);
        }

        let branch = |category: Option<&'a Channel>| {
            let mut branch = Branch {
                id: category.map(|category| category.id.as_str()),
                name: category.map(|category| category.name.as_str()),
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
                branch.channels.push(ChannelOfTree {
                    id,
                    name: &channel.name,
                    kind: kind_name(channel),
                    messages: now.messages,
                    voice_minutes: now.voice_minutes,
                    prev_messages: before.messages,
                    prev_voice_minutes: before.voice_minutes,
                    authors,
                    last_active_date: last.remove(id),
                });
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
