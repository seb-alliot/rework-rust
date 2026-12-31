//! From something that happened on Discord to the modules that listen to it.
use std::sync::atomic::{AtomicU64, Ordering};

use runique::{
    prelude::*,
    tokio::{
        sync::{Semaphore, oneshot},
        task::JoinSet,
    },
};
use twilight_gateway::{Event, EventType, EventTypeFlags, Intents};
use twilight_model::id::{Id, marker::ChannelMarker};

use super::{modules::MODULES, under_way};
use base_bot::presence;
use discord_shared::{
    module::{Heard, Listener},
    server::servers,
    voices::voice,
};

/// Handled at the same time, by connection: more would take every connection to the
/// database.
const MOST_AT_ONCE: usize = 32;
/// Waiting or handled, by connection. Past it, events are dropped rather than kept
/// without end in memory.
const MOST_KEPT: usize = 2_000;
/// Past this many channels, those where nothing is under way any more are forgotten.
const MANY_CHANNELS: usize = 500;

/// How many events were heard, by all the connections: a server may change of connection.
static HEARD: AtomicU64 = AtomicU64::new(0);

/// Those to tell, by event: looked for at each one.
static BY_EVENT: LazyLock<HashMap<EventType, Vec<(&'static str, &'static Listener)>>> =
    LazyLock::new(|| {
        let mut by_event: HashMap<EventType, Vec<_>> = HashMap::new();
        for (module, listener) in listeners() {
            for event in listener.events {
                by_event.entry(*event).or_default().push((module, listener));
            }
        }
        by_event
    });

/// Each listener, with the module it belongs to.
fn listeners() -> impl Iterator<Item = (&'static str, &'static Listener)> {
    MODULES.iter().flat_map(|module| {
        let key = module.key;
        let listeners = module.listeners.iter();
        listeners.filter_map(move |listener| Some((key?, listener)))
    })
}

/// What the modules ask of Discord: it can only be asked when the
/// bot connects.
pub fn intents() -> Intents {
    let asked = listeners().map(|(_, listener)| listener.intents);
    asked.fold(Intents::empty(), Intents::union)
}

/// The events the modules listen to.
pub fn wanted() -> EventTypeFlags {
    let kinds = listeners().flat_map(|(_, listener)| listener.events);
    kinds.fold(EventTypeFlags::empty(), |wanted, kind| {
        wanted | EventTypeFlags::from(*kind)
    })
}

/// The events of one connection.
pub struct Hearing {
    engine: AEngine,
    under_way: JoinSet<()>,
    places: Arc<Semaphore>,
    /// The last event of each channel, for the modules that hear them in order: closed once
    /// it is handled.
    last_ones: HashMap<(&'static str, Id<ChannelMarker>), oneshot::Receiver<()>>,
    is_dropping: bool,
}

impl Hearing {
    pub fn new(engine: AEngine) -> Self {
        Self {
            engine,
            under_way: JoinSet::new(),
            places: Arc::new(Semaphore::new(MOST_AT_ONCE)),
            last_ones: HashMap::new(),
            is_dropping: false,
        }
    }

    /// Hands the event to the modules that listen to it, without waiting for them.
    pub fn hear(&mut self, event: Event) {
        // Before anything is sorted out: the next events are read from it.
        let voice_before = voice::note(&event);
        let Some(listening) = BY_EVENT.get(&event.kind()) else {
            return;
        };
        if presence::is_blocked() {
            return;
        }
        let guild_id = event.guild_id().map(|id| id.to_string());
        if guild_id
            .as_deref()
            .is_some_and(|guild_id| !servers::is_served_here(guild_id))
        {
            return;
        }
        if self.is_full() {
            return;
        }
        let heard = Arc::new(Heard {
            engine: self.engine.clone(),
            guild_id,
            voice_before,
            turn: HEARD.fetch_add(1, Ordering::Relaxed),
            event,
        });
        for &(module, listener) in listening {
            let channel_id = channel_of(&heard.event).filter(|_| listener.is_in_channel_order);
            let line = channel_id.map(|id| self.line_up(module, id));
            let (heard, places) = (heard.clone(), self.places.clone());
            self.under_way.spawn(async move {
                // Before taking a place: a busy channel must not hold them all.
                let (former, _done) = line.unzip();
                if let Some(former) = former.flatten() {
                    // Closed without a word, once the former is done.
                    let _ = former.await;
                }
                // Never closed: there is always a place in the end.
                let Ok(_place) = places.acquire().await else {
                    return;
                };
                tell(module, listener, &heard).await;
            });
        }
    }

    /// What to wait for before handling an event of the channel, and what to drop once it
    /// is handled.
    fn line_up(
        &mut self,
        module: &'static str,
        channel_id: Id<ChannelMarker>,
    ) -> (Option<oneshot::Receiver<()>>, oneshot::Sender<()>) {
        if self.last_ones.len() >= MANY_CHANNELS {
            self.last_ones.retain(|_, last| {
                matches!(last.try_recv(), Err(oneshot::error::TryRecvError::Empty))
            });
        }
        let (done, last) = oneshot::channel();
        (self.last_ones.insert((module, channel_id), last), done)
    }

    fn is_full(&mut self) -> bool {
        under_way::forget_ended(&mut self.under_way);
        let is_full = self.under_way.len() >= MOST_KEPT;
        if is_full && !self.is_dropping {
            tracing::error!("trop d'événements en attente, les suivants sont perdus");
        }
        self.is_dropping = is_full;
        is_full
    }

    pub async fn finish(&mut self) {
        under_way::finish(&mut self.under_way, "événements").await;
    }
}

/// The channel of what happened to a message.
fn channel_of(event: &Event) -> Option<Id<ChannelMarker>> {
    match event {
        Event::MessageCreate(message) => Some(message.channel_id),
        Event::MessageUpdate(message) => Some(message.channel_id),
        Event::MessageDelete(message) => Some(message.channel_id),
        _ => None,
    }
}

async fn tell(module: &'static str, listener: &Listener, heard: &Heard) {
    if let Some(guild_id) = &heard.guild_id
        && !listener.is_heard_when_off
    {
        match servers::ran_lately(&heard.engine, guild_id, module).await {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                tracing::error!(module, guild_id, %error, "module impossible à vérifier");
                return;
            }
        }
    }
    if let Err(failure) = (listener.run)(heard).await {
        let event = heard.event.kind();
        tracing::error!(module, ?event, %failure, "événement en échec");
    }
}
