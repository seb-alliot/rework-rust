//! Opening the tickets that wait for a place on Discord, once one may be free. They go in
//! the order they came; one that still finds no place keeps its own.
// Bot: ticketQueueService.ts.
mod trying_again;

use runique::{prelude::*, sea_orm::Condition};

use crate::{
    TICKETS,
    cycle::{NotDone, finding::home_of, settings_of},
    records::journal,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_discord::server_content::server;
use entities_servers::guild;
use entities_support::ticket::{Column, Entity, TicketStatus};
use guild_core::{features, provisioning::UnderWay};
use trying_again::{Outcome, Queue};

/// How many are tried again at a time: each asks several things of Discord.
const MOST_AT_ONCE: u64 = 25;
/// Several channels often go together: they are followed by one pass.
const GATHERING: Duration = Duration::from_secs(3);

/// A server whose tickets wait, and one of the limits that hold them.
#[derive(PartialEq, Eq, Hash)]
pub struct Held {
    pub guild_id: String,
    /// `GUILD_CHANNELS:<server>`, `CATEGORY_CHANNELS:<category>`, `ACTIVE_THREADS:<server>`.
    pub scope: Option<String>,
}

/// The tickets opened on this server: inside a network, `guild_id` names the main one.
// Bot: the queue followed `guildId`. The tickets of a whole network waited as one, and were
// opened on the main server with its settings.
pub(super) fn opened_on(guild_id: &str) -> Condition {
    let is_old = Condition::all()
        .add(Column::OriginGuildId.is_null())
        .add(Column::GuildId.eq(guild_id));
    Condition::any()
        .add(Column::OriginGuildId.eq(guild_id))
        .add(is_old)
}

/// The servers whose tickets wait, once for each limit.
pub async fn held(db: &ADb) -> Result<HashSet<Held>, DbErr> {
    let queued = search!(Entity => Status eq TicketStatus::Queued)
        .all(db)
        .await?;
    let held = queued.into_iter().map(|ticket| Held {
        guild_id: home_of(&ticket).to_string(),
        scope: ticket.queue_scope,
    });
    Ok(held.collect())
}

/// [`let_in`] in a moment, once for all that is asked meanwhile.
pub fn let_in_soon(engine: &AEngine, guild_id: &str) {
    let Some(asked) = UnderWay::start(&format!("ticket-queue-soon:{guild_id}")) else {
        return;
    };
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        tokio::time::sleep(GATHERING).await;
        drop(asked);
        let_in_or_log(&engine, &guild_id).await;
    });
}

/// [`let_in`] on every server of this bot whose tickets wait: a place may have come free
/// while the bot was stopped, or without Discord saying so.
pub async fn let_in_everywhere(engine: &AEngine) {
    let servers = match servers_waiting(&engine.db).await {
        Ok(servers) => servers,
        Err(error) => {
            tracing::error!(%error, "file d'attente des tickets illisible");
            return;
        }
    };
    for guild_id in servers {
        let_in_or_log(engine, &guild_id).await;
    }
}

/// Without those another bot serves.
async fn servers_waiting(db: &ADb) -> Result<Vec<String>, DbErr> {
    let waiting: HashSet<String> = held(db)
        .await?
        .into_iter()
        .map(|one| one.guild_id)
        .collect();
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(guild::Column::Id.is_in(waiting))
        .filter(guild::Column::InstanceId.is_null())
        .into_tuple()
        .all(db)
        .await
}

async fn let_in_or_log(engine: &AEngine, guild_id: &str) {
    if let Err(why) = let_in(engine, guild_id).await {
        tracing::error!(%why, guild_id, "file d'attente des tickets non reprise");
    }
}

/// Opens the tickets that wait on the server, as far as there are places; gives how many
/// were. Nothing is done where the tickets are off, nor while it is already being done.
pub async fn let_in(engine: &AEngine, guild_id: &str) -> Result<usize, NotDone> {
    let Some(_turn) = UnderWay::start(&format!("ticket-queue:{guild_id}")) else {
        return Ok(0);
    };
    let db = &engine.db;
    let queued = Entity::find()
        .filter(opened_on(guild_id))
        .filter(Column::Status.eq(TicketStatus::Queued))
        .order_by_asc(Column::QueuedAt)
        .limit(MOST_AT_ONCE)
        .all(db)
        .await?;
    let Some(first) = queued.first() else {
        return Ok(0);
    };
    let known = features::of_server_named(db, guild_id).await?;
    if !known.is_some_and(|(_, _, running)| running.get(TICKETS) == Some(&true)) {
        return Ok(0);
    }
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(0);
    };
    let lang = journal::spoken(engine, guild_id).await;
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let queue = Queue {
        engine,
        guild_id,
        server,
        settings: &settings,
        lang: &lang,
    };

    // Those that wait for the same place would fail alike.
    let mut full: HashSet<String> = HashSet::new();
    let mut opened = 0;
    let mut has_changed = false;
    for ticket in &queued {
        let scope = ticket.queue_scope.as_ref();
        if scope.is_some_and(|scope| full.contains(scope)) {
            continue;
        }
        match queue.try_again(&ticket.id).await? {
            Outcome::Opened => {
                opened += 1;
                has_changed = true;
            }
            Outcome::Refused => has_changed = true,
            Outcome::StillFull(scope) => full.extend(scope),
            Outcome::Later => {}
        }
    }
    if has_changed {
        tell_pages(&first.guild_id, live_updates::TICKETS);
    }
    Ok(opened)
}
