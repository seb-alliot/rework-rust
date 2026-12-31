//! What the messages already posted say. A name tells where the arrivals are greeted, the
//! message there tells how: it was already written once. What is read stays approximate,
//! so the page shows it as it will be written.
mod role_menu;
mod rules;
mod ticket_panel;
mod welcome;
mod wording;

use runique::{prelude::*, tokio::task::JoinSet, translation::Lang};

use crate::findings::{Finding, by_name::ToRead};
use base_discord::{
    requests::messages::{Page, Posted, history},
    rights::permissions::{READ_MESSAGE_HISTORY, VIEW_CHANNEL},
    server_content::{
        expressions,
        server::{self, Channel, Member, Server, kind},
    },
};
use guild_core::language::spoken_on;

/// Past it, more messages say nothing more.
const MOST_MESSAGES: u8 = 50;
/// The channels read for each question: the first one that answers is enough.
const MOST_CHANNELS: usize = 3;

/// The messages of a channel, from the oldest.
type Histories = HashMap<String, Vec<Posted>>;

/// What the readings need of the server.
struct Reading<'a> {
    server: &'a Server,
    own_id: &'a str,
    /// The identifiers of its emojis.
    emojis: HashSet<String>,
    /// What Kotbo writes in on the server.
    lang: Lang,
}

impl Reading<'_> {
    /// Whether another bot wrote it: what Kotbo is to replace. Discord marks a webhook as
    /// a bot too.
    fn is_of_other_bot(&self, message: &Posted) -> bool {
        message.author.bot && message.author.id != self.own_id
    }

    /// The text `key` as Kotbo writes it on the server.
    fn usual(&self, key: &str) -> String {
        self.lang.get(key).to_string()
    }
}

/// One finding for each question at the most: two for the same one would have the staff
/// choose between two approximate readings.
pub async fn find(db: &ADb, server: &Server, own_id: &str, to_read: ToRead<'_>) -> Vec<Finding> {
    let ToRead {
        mut welcome,
        mut rules,
        mut ticket_panel,
        mut roles,
    } = to_read;
    let mut channels = Vec::new();
    for asked in [&mut welcome, &mut rules, &mut ticket_panel, &mut roles] {
        asked.truncate(MOST_CHANNELS);
        channels.extend(asked.iter().copied());
    }
    if channels.is_empty() {
        return Vec::new();
    }
    let (histories, emojis, lang) = tokio::join!(
        histories(server, own_id, &channels),
        emojis_of(server.id()),
        spoken_on(db, server.id()),
    );
    if histories.is_empty() {
        return Vec::new();
    }
    let reading = Reading {
        server,
        own_id,
        emojis,
        lang,
    };
    let read = |channel: &&Channel| histories.get(&channel.id).map(Vec::as_slice);
    let found = [
        welcome
            .iter()
            .find_map(|channel| welcome::inspect(&reading, channel, read(channel)?)),
        rules
            .iter()
            .find_map(|channel| rules::inspect(&reading, channel, read(channel)?)),
        ticket_panel
            .iter()
            .find_map(|channel| ticket_panel::inspect(&reading, channel, read(channel)?)),
        roles
            .iter()
            .find_map(|channel| role_menu::inspect(&reading, channel, read(channel)?)),
    ];
    found.into_iter().flatten().collect()
}

/// Without them, the emojis of a server are left aside: one of another server would be
/// written as a raw code.
async fn emojis_of(guild_id: &str) -> HashSet<String> {
    match expressions::emojis(guild_id).await {
        Ok(emojis) => emojis.into_iter().map(|emoji| emoji.id).collect(),
        Err(error) => {
            tracing::warn!(%error, guild_id, "emojis du serveur illisibles");
            HashSet::new()
        }
    }
}

/// Only the channels the bot may read and where somebody wrote, each once.
async fn histories(server: &Server, own_id: &str, channels: &[&Channel]) -> Histories {
    let guild_id = server.id();
    let kept = match server::member(guild_id, own_id).await {
        Ok(kept) => kept,
        Err(error) => {
            tracing::warn!(%error, guild_id, "droits du bot illisibles");
            return Histories::new();
        }
    };
    let Some(bot) = (*kept).as_ref() else {
        return Histories::new();
    };
    let readable: HashSet<String> = channels
        .iter()
        .filter(|channel| is_readable(server, bot, channel))
        .map(|channel| channel.id.clone())
        .collect();

    let mut asked = JoinSet::new();
    for channel_id in readable {
        asked.spawn(async move {
            let messages = history(&channel_id, MOST_MESSAGES, Page::Latest).await;
            (channel_id, messages)
        });
    }
    let mut read = Histories::new();
    for (channel_id, messages) in asked.join_all().await {
        match messages {
            Ok(mut messages) if !messages.is_empty() => {
                messages.reverse();
                read.insert(channel_id, messages);
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, channel_id, "historique du salon illisible"),
        }
    }
    read
}

fn is_readable(server: &Server, bot: &Member, channel: &Channel) -> bool {
    matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)
        && server.allows(&channel.id, bot, VIEW_CHANNEL | READ_MESSAGE_HISTORY)
}
