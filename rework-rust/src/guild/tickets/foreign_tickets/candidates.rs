//! The channels that may hold a ticket of another bot, and what a batch of them holds.
use std::collections::HashSet;

use runique::{
    prelude::{Serialize, *},
    sea_orm::Condition,
};

use super::{
    inspection::{inspect, parent_of},
    recognition::looks_like_ticket,
};
use crate::{cycle::NotDone, setup::settings::TicketSettings};
use base_database::server_part::ServerPart;
use base_discord::server_content::{
    server::{self, Channel, Server, kind},
    threads,
};
use base_writing::format::IsoDate;
use entities_support::ticket;

/// The channels read at once: each asks Discord twice.
const BATCH: usize = 25;

/// A server as it is now; its candidates are among its channels and its old threads.
pub(super) struct Candidates {
    pub server: Arc<Option<Server>>,
    old_threads: Vec<Channel>,
    ids: Vec<String>,
}

impl Candidates {
    pub fn server(&self) -> Result<&Server, NotDone> {
        let server = (*self.server).as_ref();
        server.ok_or_else(|| NotDone::Failed("serveur introuvable sur Discord".to_string()))
    }

    /// `None` for a channel that isn't a candidate.
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.ids.iter().find(|known| *known == id)?;
        let server = (*self.server).as_ref()?;
        let old = || self.old_threads.iter().find(|thread| thread.id == id);
        server.channel(id).or_else(old)
    }
}

/// The category of the channel; of the channel it was opened in, for a thread.
pub(super) fn category_of<'a>(server: &'a Server, channel: &'a Channel) -> Option<&'a str> {
    if channel.is_thread() {
        parent_of(server, channel)?.parent_id()
    } else {
        channel.parent_id()
    }
}

/// The channels no ticket has and which may come from another bot, always in the same
/// order.
pub(super) async fn candidates(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    categories: &[String],
) -> Result<Candidates, NotDone> {
    let on_discord = server::read_again(guild_id).await?;
    let mut found = Candidates {
        server: on_discord,
        old_threads: Vec::new(),
        ids: Vec::new(),
    };
    let taken = taken(db, guild_id, data_id).await?;
    let server = found.server()?;
    let looks = |channel: &Channel| {
        let parent = parent_of(server, channel).map(|parent| parent.name.as_str());
        let topic = channel.topic.as_deref().filter(|_| !channel.is_thread());
        looks_like_ticket(&channel.name, parent, topic)
    };
    let is_chosen = |channel: &Channel| {
        let category = category_of(server, channel);
        category.is_some_and(|id| categories.iter().any(|chosen| chosen == id))
    };

    let texts = || {
        server
            .channels
            .iter()
            .filter(|channel| channel.kind == kind::TEXT)
    };
    let mut old_threads: Vec<Channel> = Vec::new();
    for parent in texts().filter(|channel| is_chosen(channel) || looks(channel)) {
        let (private, public) = tokio::join!(
            threads::archived_private(&parent.id),
            threads::archived(&parent.id),
        );
        for threads in [private, public] {
            match threads {
                Ok(threads) => old_threads.extend(threads),
                Err(error) => {
                    tracing::warn!(%error, channel_id = parent.id, "fils archivés illisibles");
                }
            }
        }
    }

    let threads = server.channels.iter().filter(|channel| channel.is_thread());
    let all = texts().chain(threads).chain(&old_threads);
    let mut ids: Vec<String> = all
        .filter(|channel| !taken.contains(&channel.id))
        // A thread seldom has « ticket » in its name: the channel it is in tells it.
        .filter(|channel| {
            if categories.is_empty() {
                looks(channel)
            } else {
                is_chosen(channel)
            }
        })
        .map(|channel| channel.id.clone())
        .collect();
    ids.sort();
    ids.dedup();
    found.ids = ids;
    found.old_threads = old_threads;
    Ok(found)
}

/// The channels the tickets of the server already use.
async fn taken(db: &ADb, guild_id: &str, data_id: &str) -> Result<HashSet<String>, DbErr> {
    type Place = (Option<String>, Option<String>);

    let (channel, thread) = (ticket::Column::ChannelId, ticket::Column::ThreadId);
    let places = search!(ticket::Entity => GuildId eq data_id)
        .filter(
            Condition::any()
                .add(channel.is_not_null())
                .add(thread.is_not_null()),
        )
        .into_select()
        .select_only()
        .columns([channel, thread])
        .into_tuple::<Place>()
        .all(db);
    let (places, settings) = tokio::try_join!(places, TicketSettings::of_server(db, guild_id))?;
    let mut taken: HashSet<String> = places
        .into_iter()
        .flat_map(|(channel, thread)| [channel, thread])
        .flatten()
        .collect();
    if let Some(settings) = settings {
        let own = [
            settings.ticket_channel_id,
            settings.ticket_log_channel_id,
            settings.ticket_dm_relay_channel_id,
            settings.ticket_approval_channel_id,
        ];
        taken.extend(own.into_iter().flatten());
    }
    Ok(taken)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    channel_id: String,
    channel_name: String,
    category_name: Option<String>,
    status: &'static str,
    opener_id: String,
    opener_name: String,
    opener_source: &'static str,
    bot_name: Option<String>,
    confident: bool,
    created_at: Option<IsoDate>,
}

/// What a batch of channels holds.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Scanned {
    candidates: Vec<Candidate>,
    unreadable: usize,
    total: usize,
    /// `None` once all of them are read.
    next_offset: Option<usize>,
}

pub(super) async fn scan(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    categories: &[String],
    offset: usize,
) -> Result<Scanned, NotDone> {
    let all = candidates(db, guild_id, data_id, categories).await?;
    let total = all.ids.len();
    let batch = all.ids.iter().skip(offset).take(BATCH);
    let next = offset + batch.len();
    let mut found = Vec::new();
    let mut unreadable = 0;
    for id in batch {
        match look_at(&all, id, !categories.is_empty()).await {
            Ok(Some(candidate)) => found.push(candidate),
            Ok(None) => {}
            Err(why) => {
                unreadable += 1;
                tracing::warn!(%why, channel_id = id, "salon à reprendre illisible");
            }
        }
    }
    Ok(Scanned {
        candidates: found,
        unreadable,
        total,
        next_offset: (next < total).then_some(next),
    })
}

async fn look_at(
    all: &Candidates,
    id: &str,
    is_chosen: bool,
) -> Result<Option<Candidate>, NotDone> {
    let server = all.server()?;
    let Some(channel) = all.channel(id) else {
        return Ok(None);
    };
    let Some(ticket) = inspect(server, channel, is_chosen).await? else {
        return Ok(None);
    };
    let opener = server::ask_user(&ticket.opener_id).await?;
    let Some(opener) = opener.filter(|opener| !opener.bot) else {
        return Ok(None);
    };
    let bot = match &ticket.bot_id {
        Some(id) => server::ask_user(id).await?,
        None => None,
    };
    Ok(Some(Candidate {
        channel_id: channel.id.clone(),
        channel_name: channel.name.clone(),
        category_name: parent_of(server, channel).map(|parent| parent.name.clone()),
        status: ticket.status.db_value(),
        opener_id: ticket.opener_id,
        opener_name: opener.username,
        opener_source: ticket.clue.name(),
        bot_name: bot.map(|bot| bot.username),
        confident: ticket.is_sure,
        created_at: made_at(id).map(IsoDate),
    }))
}

/// When Discord made what has this identifier, which tells it.
pub(super) fn made_at(id: &str) -> Option<NaiveDateTime> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;

    let id: i64 = id.parse().ok()?;
    let at = runique::chrono::DateTime::from_timestamp_millis((id >> 22) + DISCORD_STARTED_MS)?;
    Some(at.naive_utc())
}
