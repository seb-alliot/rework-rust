//! What Discord says of the bot's own place in voice, while it is there or on its way.
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use runique::{
    prelude::{Duration, HashMap, LazyLock, tracing},
    tokio::{
        sync::watch,
        time::{sleep, timeout},
    },
};
use twilight_model::{
    gateway::event::Event,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};

use super::NoVoice;

/// For who speaks to end what they began.
const LONGEST_END: Duration = Duration::from_secs(5);
/// For the connection to Discord to send what it was given last.
const SENDING: Duration = Duration::from_millis(300);

/// Where the voice of the server goes through.
#[derive(Clone)]
pub(super) struct Address {
    pub endpoint: String,
    pub token: String,
}

/// Both halves come in any order.
#[derive(Clone, Default)]
pub(super) struct Told {
    /// Known once the bot is in the channel.
    pub session_id: Option<String>,
    /// `None` too while Discord looks for another place to speak through.
    pub address: Option<Address>,
    /// Put out of the channel, moved to another one, or asked to leave.
    pub is_over: bool,
}

impl Told {
    pub fn is_settled(&self) -> bool {
        self.is_over || (self.session_id.is_some() && self.address.is_some())
    }
}

struct Stay {
    channel_id: Id<ChannelMarker>,
    bot_id: Id<UserMarker>,
    told: watch::Sender<Told>,
}

impl Stay {
    fn end(&self) {
        self.told.send_modify(|told| told.is_over = true);
    }
}

type Stays = HashMap<Id<GuildMarker>, Stay>;

/// One a server: Discord allows no more.
static STAYS: LazyLock<Mutex<Stays>> = LazyLock::new(Mutex::default);
static IS_STOPPING: AtomicBool = AtomicBool::new(false);

fn stays() -> MutexGuard<'static, Stays> {
    STAYS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// To call before Discord is asked for the channel: its answer would be missed.
pub(super) fn begin(
    guild_id: Id<GuildMarker>,
    channel_id: Id<ChannelMarker>,
    bot_id: Id<UserMarker>,
) -> Result<watch::Receiver<Told>, NoVoice> {
    let mut stays = stays();
    if IS_STOPPING.load(Ordering::SeqCst) {
        return Err(NoVoice::Stopping);
    }
    if stays.contains_key(&guild_id) {
        return Err(NoVoice::Because("déjà en vocal sur ce serveur"));
    }
    let (told, heard) = watch::channel(Told::default());
    let stay = Stay {
        channel_id,
        bot_id,
        told,
    };
    stays.insert(guild_id, stay);
    Ok(heard)
}

pub(super) fn end(guild_id: Id<GuildMarker>) {
    stays().remove(&guild_id);
}

/// Called by [`crate::voice::note`], for the events to be read in the order they come.
pub fn note(event: &Event) {
    match event {
        Event::VoiceStateUpdate(state) => {
            let stays = stays();
            let Some(stay) = state.guild_id.and_then(|id| stays.get(&id)) else {
                return;
            };
            if state.user_id != stay.bot_id {
                return;
            }
            let is_there = state.channel_id == Some(stay.channel_id);
            stay.told.send_modify(|told| {
                if is_there {
                    told.session_id = Some(state.session_id.clone());
                } else if told.session_id.is_some() {
                    // Not there yet, it was only leaving where it was before.
                    told.is_over = true;
                }
            });
        }
        Event::VoiceServerUpdate(update) => {
            if let Some(stay) = stays().get(&update.guild_id) {
                let address = update.endpoint.clone().map(|endpoint| Address {
                    endpoint,
                    token: update.token.clone(),
                });
                stay.told.send_modify(|told| told.address = address);
            }
        }
        Event::GuildDelete(left) => {
            if let Some(stay) = stays().get(&left.id) {
                stay.end();
            }
        }
        _ => {}
    }
}

/// See [`crate::voice::forget`]: Discord puts the bot out of voice with its session.
pub fn forget(is_wanted: impl Fn(&str) -> bool) {
    for (guild_id, stay) in stays().iter() {
        if is_wanted(&guild_id.to_string()) {
            stay.end();
        }
    }
}

/// Leaves every channel, and enters none any more. To call while the connections to
/// Discord still run.
pub async fn end_all() {
    IS_STOPPING.store(true, Ordering::SeqCst);
    if is_nowhere() {
        return;
    }
    for stay in stays().values() {
        stay.end();
    }
    let left = async {
        while !is_nowhere() {
            sleep(Duration::from_millis(50)).await;
        }
    };
    if timeout(LONGEST_END, left).await.is_err() {
        tracing::warn!("salons vocaux quittés avant la fin de ce qui s'y passait");
    }
    sleep(SENDING).await;
}

fn is_nowhere() -> bool {
    stays().is_empty()
}
