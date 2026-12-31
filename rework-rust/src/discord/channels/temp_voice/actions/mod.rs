//! What the panel changes: the channel, its members, for whom it is reserved.
//!
//! Each change waits for the turn of the channel, then judges the rights on the channel as
//! it is at that moment: a button may have been shown long before.
pub mod banned_words;
pub mod channel_settings;
pub mod forms;
pub mod lock;
pub mod members;
pub mod reservation;
pub mod visibility;
pub mod write_exception;
pub mod write_questions;
pub mod writing_mode;

use runique::{prelude::DbErr, tokio::sync::OwnedMutexGuard};

use base_discord::DiscordError;
use discord_shared::checks::failures::Failed;
use guild_temp_voice::acting::Action;

use crate::{
    channel::OnDiscord, clicks::click::Click, life::of_discord, panel::icons::LOCK, turns,
};

/// Why an action goes no further.
pub enum Stop {
    /// The member is told, and nothing failed.
    Told(String),
    Failed(Failed),
}

impl From<Failed> for Stop {
    fn from(failure: Failed) -> Self {
        Self::Failed(failure)
    }
}

impl From<DiscordError> for Stop {
    fn from(error: DiscordError) -> Self {
        Self::Failed(of_discord(error))
    }
}

impl From<DbErr> for Stop {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.into())
    }
}

/// The turn of a channel, held as long as this is, and the channel just read.
pub struct Begun {
    pub channel: OnDiscord,
    pub turn: OwnedMutexGuard<()>,
}

/// The turn of the channel, for its owner or the staff as they are once it comes. What is
/// told to the member is told after it: nothing here answers.
pub async fn enter(click: &mut Click<'_>) -> Result<OwnedMutexGuard<()>, Stop> {
    let turn = turns::wait_for_channel(&click.channel_id).await;
    click.look_again()?;
    click.stop_strangers()?;
    Ok(turn)
}

/// [`enter`] for who may do `action`, the channel read.
pub async fn begin(click: &mut Click<'_>, action: Action) -> Result<Begun, Stop> {
    let turn = enter(click).await?;
    allowed(click, action)?;
    let channel = OnDiscord::read(&click.around.guild_id, &click.channel_id).await?;
    Ok(Begun { channel, turn })
}

/// Stops who may not do `action`, with the reason why.
pub fn allowed(click: &Click<'_>, action: Action) -> Result<(), Stop> {
    let may = click.may(action);
    may.map_err(|refusal| Stop::Told(click.icons.before(LOCK, &refusal.said)))
}
