//! The whole history of a server, sent for AegisAI to learn from: asked by an administrator
//! of Kotbo, and only for a server that agreed to it. Taken back meanwhile, it stops.
//!
//! The queue holds the messages back: nothing is added while it is long, for what is
//! written now to keep its place, nor while AegisAI is out of reach.
// Bot: aegisTrainingSync.ts.
use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::{prelude::*, tokio::sync::Mutex as Turn};

use super::{
    PAGE, Reading,
    channels::{Channel, readable},
    training_state::{State, Status, UnderWay, moment},
};
use crate::{
    aegis::{
        api,
        queue::{self, Job, Purpose},
        settings::{self, Settings},
    },
    refused,
};
use base_discord::{
    DiscordError,
    requests::messages::{self, Page},
    server_content::server,
};
use discord_shared::{failures::Failed, servers};
use entities_protection::aegis_config::{Column, Entity};
use guild_core::network::data_server;

const MOST_WAITING: usize = 1000;
const BETWEEN_PAGES: Duration = Duration::from_millis(250);
const BETWEEN_LOOKS: Duration = Duration::from_secs(1);
const WRITTEN_EVERY: Duration = Duration::from_secs(5);
/// The servers waiting for their turn would pass for cut.
const TOUCHED_EVERY: Duration = Duration::from_secs(30);
const TRIES: usize = 30;
const BETWEEN_TRIES: Duration = Duration::from_secs(2);

/// Those being sent, or waiting for their turn.
static RUNNING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

fn running() -> MutexGuard<'static, HashSet<String>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The servers whose sending starts or goes on, and those where it already runs.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    started: Vec<String>,
    already_running: Vec<String>,
}

type Waiting = Arc<Turn<VecDeque<(String, State)>>>;

/// Starts with one server, or with all those that agreed; they are read one after the other.
pub async fn start(engine: &AEngine, guild_id: Option<&str>) -> Result<Started, Failed> {
    let db = &engine.db;
    let mut agreed = search!(Entity => TrainingConsent eq true);
    if let Some(guild_id) = guild_id {
        agreed = agreed.filter(Column::GuildId.eq(guild_id));
    }
    let mut started = Started::default();
    let mut waiting = VecDeque::new();
    for row in agreed.all(db).await? {
        let guild_id = row.guild_id.clone();
        // The own settings of a server that shares those of another aren't used.
        if data_server(db, &guild_id).await != guild_id
            || !servers::is_still_served(&guild_id).await
        {
            continue;
        }
        let previous = State::of(&row);
        let is_alive = previous.as_ref().is_some_and(State::is_alive);
        if is_alive || !running().insert(guild_id.clone()) {
            started.already_running.push(guild_id);
            continue;
        }
        let mut state = State::after(previous);
        if let Err(error) = state.write(db, &guild_id).await {
            running().remove(&guild_id);
            for (guild_id, _) in &waiting {
                running().remove(guild_id);
            }
            return Err(error.into());
        }
        started.started.push(guild_id.clone());
        waiting.push_back((guild_id, state));
    }
    if !waiting.is_empty() {
        let waiting = Arc::new(Turn::new(waiting));
        tokio::spawn(keep_alive(db.clone(), Arc::clone(&waiting)));
        tokio::spawn(send_all(engine.clone(), waiting));
    }
    Ok(started)
}

async fn keep_alive(db: ADb, waiting: Waiting) {
    loop {
        tokio::time::sleep(TOUCHED_EVERY).await;
        // Held until all are written: none starts meanwhile.
        let mut waiting = waiting.lock().await;
        if waiting.is_empty() {
            return;
        }
        for (guild_id, state) in waiting.iter_mut() {
            if let Err(error) = state.write(&db, guild_id).await {
                tracing::warn!(%error, guild_id, "attente du renvoi AegisAI non notée");
            }
        }
    }
}

async fn send_all(engine: AEngine, waiting: Waiting) {
    loop {
        let next = waiting.lock().await.pop_front();
        let Some((guild_id, state)) = next else {
            return;
        };
        let sent = tokio::spawn({
            let (engine, guild_id) = (engine.clone(), guild_id.clone());
            async move {
                let mut sending = Sending {
                    engine: &engine,
                    guild_id: &guild_id,
                    state,
                    written: Instant::now(),
                };
                sending.run().await;
            }
        });
        if let Err(error) = sent.await {
            tracing::error!(%error, guild_id, "renvoi AegisAI interrompu");
        }
        running().remove(&guild_id);
    }
}

struct Sending<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    state: State,
    written: Instant,
}

impl Sending<'_> {
    async fn run(&mut self) {
        let guild_id = self.guild_id;
        self.state.status = Status::InProgress;
        self.write().await;
        let status = match self.send().await {
            Ok(true) => Status::Completed,
            Ok(false) => Status::Cancelled,
            // What was read is kept: started again, it goes on from there.
            Err(error) => {
                self.state.error = Some(error.told().to_string());
                tracing::error!(?error, guild_id, "renvoi AegisAI en échec");
                Status::Failed
            }
        };
        self.state.status = status;
        self.state.completed_at = (status != Status::Failed).then(moment);
        self.write().await;
        let (scanned, queued) = (self.state.scanned, self.state.queued);
        tracing::info!(guild_id, ?status, scanned, queued, "renvoi AegisAI terminé");
    }

    async fn write(&mut self) {
        self.written = Instant::now();
        let guild_id = self.guild_id;
        if let Err(error) = self.state.write(&self.engine.db, guild_id).await {
            tracing::warn!(%error, guild_id, "état du renvoi AegisAI non enregistré");
        }
    }

    async fn write_at_times(&mut self) {
        if self.written.elapsed() >= WRITTEN_EVERY {
            self.write().await;
        }
    }

    /// `false` when the server doesn't agree any more.
    async fn send(&mut self) -> Result<bool, Failed> {
        if self.agreed().await?.is_none() {
            return Ok(false);
        }
        let server = server::server(self.guild_id).await.map_err(refused)?;
        let Some(server) = (*server).as_ref() else {
            return Err(Failed::Undelivered("le bot n'est plus sur ce serveur"));
        };
        let mut reading = Reading::of(self.engine, server, Purpose::Training);
        let channels = readable(server).await?;
        self.state.channels_total = channels.len();
        let done: Option<u64> = self
            .state
            .done_through
            .as_deref()
            .and_then(|id| id.parse().ok());
        for (at, channel) in channels.iter().enumerate() {
            if done.is_some_and(|done| channel.id <= done) {
                continue;
            }
            self.state.channels_done = at;
            if !self.send_channel(&mut reading, channel).await? {
                return Ok(false);
            }
            self.state.done_through = Some(channel.id.to_string());
            self.state.current = None;
            self.state.channels_done = at + 1;
            self.write().await;
        }
        Ok(true)
    }

    /// A channel that can't be read any more is left out.
    async fn send_channel(
        &mut self,
        reading: &mut Reading<'_>,
        channel: &Channel,
    ) -> Result<bool, Failed> {
        let channel_id = channel.id.to_string();
        let current = self.state.current.take();
        let mut before = current
            .filter(|current| current.channel_id == channel_id)
            .and_then(|current| current.before);
        loop {
            self.state.current = Some(UnderWay {
                channel_id: channel_id.clone(),
                name: channel.name.clone(),
                before: before.clone(),
            });
            self.write_at_times().await;
            let Some(settings) = self.wait_for_room().await? else {
                return Ok(false);
            };
            let start = before.as_deref().map_or(Page::Latest, Page::Before);
            let page = match messages::history(&channel_id, PAGE, start).await {
                Ok(page) => page,
                Err(error @ DiscordError::Refused(403 | 404)) => {
                    let guild_id = self.guild_id;
                    tracing::warn!(%error, guild_id, channel_id, "salon illisible, ignoré");
                    self.state.channels_skipped += 1;
                    return Ok(true);
                }
                Err(error) => return Err(refused(error)),
            };
            for message in &page {
                self.state.scanned += 1;
                if let Some(job) = reading.job_of(channel, message, &settings).await? {
                    self.add(job).await?;
                    self.state.queued += 1;
                }
            }
            if page.len() < usize::from(PAGE) {
                return Ok(true);
            }
            before = page.last().map(|oldest| oldest.id.clone());
            tokio::time::sleep(BETWEEN_PAGES).await;
        }
    }

    /// The settings of a server that still agrees.
    async fn agreed(&self) -> Result<Option<Arc<Settings>>, DbErr> {
        let settings = settings::to_send(&self.engine.db, self.guild_id).await?;
        Ok(settings.filter(|settings| settings.shares_messages()))
    }

    /// Waits for AegisAI and for the queue. `None` once the server doesn't agree any more.
    async fn wait_for_room(&mut self) -> Result<Option<Arc<Settings>>, DbErr> {
        while queue::depth() >= MOST_WAITING || !api::is_available() {
            tokio::time::sleep(BETWEEN_LOOKS).await;
            self.write_at_times().await;
            if self.agreed().await?.is_none() {
                return Ok(None);
            }
        }
        self.agreed().await
    }

    /// A full queue empties: it is waited for rather than losing the message.
    async fn add(&self, job: Job) -> Result<(), Failed> {
        for _ in 0..TRIES {
            if queue::add(self.engine, job.clone()).await {
                return Ok(());
            }
            tokio::time::sleep(BETWEEN_TRIES).await;
        }
        Err(Failed::Undelivered(
            "la file AegisAI n'accepte plus de messages",
        ))
    }
}
