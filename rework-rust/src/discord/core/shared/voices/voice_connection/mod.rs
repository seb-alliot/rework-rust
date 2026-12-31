//! The bot in a voice channel: it enters it, speaks there, and leaves it whatever happens.
//! `songbird` only speaks: which channel, and through where, is settled with Discord here.
//!
//! The bot is in one channel a server at the most. The one who asks for it drops the
//! [`Connection`] to leave.
mod gateway;
mod stays;

use std::fmt;

use runique::{
    prelude::{Duration, tracing},
    tokio::{
        pin, select,
        sync::watch,
        time::{sleep, timeout},
    },
};
use songbird::{Config, ConnectionInfo, Driver, tracks::TrackHandle};
use twilight_gateway::MessageSender;
use twilight_model::{
    gateway::payload::outgoing::UpdateVoiceState,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};

pub use gateway::reached_by;
pub use stays::{end_all, forget, note};

use crate::voices::voice;
use base_discord::{DiscordError, server_content::server};
use stays::Told;

/// To be in the channel and ready to speak, as the TypeScript bot allows.
const LONGEST_ENTRY: Duration = Duration::from_secs(20);
/// Without a connection, a sound neither moves nor ends.
const LONGEST_SOUND: Duration = Duration::from_secs(15);
/// The length of a packet of voice.
const PACKET: Duration = Duration::from_millis(20);

const PUT_OUT: NoVoice = NoVoice::Because("sorti du salon vocal");

/// Why the bot can't speak, or no longer can.
#[derive(Debug)]
pub enum NoVoice {
    /// The bot itself stops.
    Stopping,
    Discord(DiscordError),
    Because(&'static str),
    Unconnected(String),
}

impl fmt::Display for NoVoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopping => f.write_str("le bot s'arrête"),
            Self::Discord(error) => write!(f, "Discord : {error}"),
            Self::Because(reason) => f.write_str(reason),
            Self::Unconnected(why) => write!(f, "serveur vocal : {why}"),
        }
    }
}

/// The bot in a voice channel. Dropped, it leaves it.
pub struct Connection {
    guild_id: Id<GuildMarker>,
    channel_id: Id<ChannelMarker>,
    bot_id: Id<UserMarker>,
    gateway: MessageSender,
    told: watch::Receiver<Told>,
    driver: Driver,
    /// Where it speaks through: Discord may change it at any time.
    through: Option<ConnectionInfo>,
}

/// Enters the channel, deafened: the bot hears nobody.
pub async fn join(guild_id: &str, channel_id: &str) -> Result<Connection, NoVoice> {
    const UNREADABLE: NoVoice = NoVoice::Because("identifiant illisible");

    let bot = server::bot_id().await.map_err(NoVoice::Discord)?;
    let guild: Id<GuildMarker> = guild_id.parse().map_err(|_| UNREADABLE)?;
    let channel_id = channel_id.parse().map_err(|_| UNREADABLE)?;
    let bot_id = bot.parse().map_err(|_| UNREADABLE)?;
    let gateway = gateway::of_server(guild).ok_or(NoVoice::Because(
        "aucune connexion à Discord pour ce serveur",
    ))?;
    let told = stays::begin(guild, channel_id, bot_id)?;
    let mut connection = Connection {
        guild_id: guild,
        channel_id,
        bot_id,
        gateway,
        told,
        driver: Driver::new(Config::default()),
        through: None,
    };
    // Already there since a brutal stop, Discord would have nothing to tell.
    if voice::place_of(guild_id, &bot).is_some() {
        connection.go_to(None)?;
    }
    connection.go_to(Some(channel_id))?;
    connection.follow().await?;
    Ok(connection)
}

impl Connection {
    /// Whether the bot is no longer in the channel.
    pub fn is_lost(&self) -> bool {
        self.told.borrow().is_over
    }

    /// Ends once the bot is no longer in the channel.
    pub fn lost(&self) -> impl Future<Output = ()> + Send + use<> {
        let mut told = self.told.clone();
        async move {
            _ = told.wait_for(|told| told.is_over).await;
        }
    }

    /// Plays an Ogg file of Opus to its end.
    pub async fn play(&mut self, sound: &'static [u8]) -> Result<(), NoVoice> {
        self.follow().await?;
        let track = self.driver.play_only_input(sound.into());
        let ended = timeout(LONGEST_SOUND, ended(track));
        pin!(ended);
        loop {
            select! {
                done = &mut ended => {
                    return done.map_err(|_| NoVoice::Because("son jamais terminé"));
                }
                changed = self.told.changed() => {
                    changed.map_err(|_| PUT_OUT)?;
                    self.follow().await?;
                }
            }
        }
    }

    /// Speaks through where Discord last said to.
    async fn follow(&mut self) -> Result<(), NoVoice> {
        const TOO_LONG: NoVoice = NoVoice::Because("connexion vocale trop longue");

        timeout(LONGEST_ENTRY, self.settle())
            .await
            .map_err(|_| TOO_LONG)?
    }

    async fn settle(&mut self) -> Result<(), NoVoice> {
        let told = self.told.wait_for(Told::is_settled).await;
        let told = told.map_err(|_| PUT_OUT)?.clone();
        let (false, Some(session_id), Some(address)) =
            (told.is_over, told.session_id, told.address)
        else {
            return Err(PUT_OUT);
        };
        let through = ConnectionInfo {
            channel_id: self.channel_id.into_nonzero().into(),
            endpoint: address.endpoint,
            guild_id: self.guild_id.into_nonzero().into(),
            session_id,
            token: address.token,
            user_id: self.bot_id.into_nonzero().into(),
        };
        if self.through.as_ref() == Some(&through) {
            return Ok(());
        }
        let connected = self.driver.connect(through.clone());
        let lost = self.lost();
        select! {
            done = connected => done.map_err(|error| NoVoice::Unconnected(error.to_string()))?,
            () = lost => return Err(PUT_OUT),
        }
        self.through = Some(through);
        Ok(())
    }

    fn go_to(&self, channel_id: Option<Id<ChannelMarker>>) -> Result<(), NoVoice> {
        let asked = UpdateVoiceState::new(self.guild_id, channel_id, true, false);
        self.gateway
            .command(&asked)
            .map_err(|_| NoVoice::Because("connexion à Discord fermée"))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.driver.leave();
        if let Err(error) = self.go_to(None) {
            tracing::debug!(%error, "départ du salon vocal non annoncé");
        }
        // Last: the stop of the bot waits for it.
        stays::end(self.guild_id);
    }
}

async fn ended(track: TrackHandle) {
    while track.get_info().await.is_ok() {
        sleep(PACKET).await;
    }
}
