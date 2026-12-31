//! The numbers members write in the channel while they play `/guess`, in memory only: a
//! game under way is lost when the bot stops.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{
    prelude::{Duration, LazyLock},
    tokio::{
        sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
        time::{Instant, timeout_at},
    },
};
use twilight_model::gateway::event::Event;

use discord_shared::{failures::Failed, module::Heard};

/// For the whole game.
const LONGEST_GAME: Duration = Duration::from_secs(60);

pub struct Proposal {
    pub message_id: String,
    pub number: i64,
}

struct Waiting {
    channel_id: String,
    user_id: String,
    until: Instant,
    sent: UnboundedSender<Proposal>,
}

static WAITING: LazyLock<Mutex<Vec<Waiting>>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Vec<Waiting>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a member proposes, in the order they wrote it.
pub struct Proposals {
    received: UnboundedReceiver<Proposal>,
    until: Instant,
}

impl Proposals {
    pub fn of(channel_id: &str, user_id: &str) -> Self {
        let (sent, received) = unbounded_channel();
        let until = Instant::now() + LONGEST_GAME;
        waiting().push(Waiting {
            channel_id: channel_id.to_string(),
            user_id: user_id.to_string(),
            until,
            sent,
        });
        Self { received, until }
    }

    /// `None` once the time is up.
    pub async fn next(&mut self) -> Option<Proposal> {
        timeout_at(self.until, self.received.recv()).await.ok()?
    }
}

/// Gives a number to the games that wait for it. Only a message that is nothing but a
/// number is one: the others are ordinary messages.
pub async fn heard(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageCreate(message) = &heard.event else {
        return Ok(());
    };
    let mut waiting = waiting();
    let now = Instant::now();
    waiting.retain(|game| !game.sent.is_closed() && game.until > now);
    if waiting.is_empty() {
        return Ok(());
    }
    let Ok(number) = message.content.trim().parse() else {
        return Ok(());
    };
    let channel_id = message.channel_id.to_string();
    let user_id = message.author.id.to_string();
    let games = waiting.iter();
    for game in games.filter(|game| game.channel_id == channel_id && game.user_id == user_id) {
        let proposal = Proposal {
            message_id: message.id.to_string(),
            number,
        };
        // A game just over listens no more.
        game.sent.send(proposal).ok();
    }
    Ok(())
}
