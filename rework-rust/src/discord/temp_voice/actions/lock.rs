//! Closing the channel to those who weren't let in, and opening it again.
use guild_temp_voice::acting::Action;

use super::{Begun, Stop, begin};
use crate::{
    channel::{locking, visibility::follow_access},
    clicks::{click::Click, doors},
    panel::icons::of_lock,
    sub_panels::Tab,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// The one button there is now, which says the state.
    Toggle,
    /// The two there were.
    Lock,
    Unlock,
}

pub async fn change(click: &mut Click<'_>, wish: Wish) -> Result<(), Stop> {
    let changed = write(click, wish).await;
    click.refresh_after(&changed);
    let is_locked = changed?;
    let name = match (wish, is_locked) {
        (Wish::Toggle, true) => "locked",
        (Wish::Toggle, false) => "unlocked",
        (_, true) => "locked_legacy",
        (_, false) => "unlocked_legacy",
    };
    if wish == Wish::Toggle {
        doors::redraw(click, Tab::Channel).await;
    }
    click
        .answers
        .tell(click.text(of_lock(is_locked), name))
        .await;
    Ok(())
}

/// Gives whether it is locked in the end.
async fn write(click: &mut Click<'_>, wish: Wish) -> Result<bool, Stop> {
    let Begun {
        mut channel,
        turn: _turn,
    } = begin(click, Action::Lock).await?;
    let (around, open) = (&click.around, &click.open);
    let locks = match wish {
        Wish::Toggle => !channel.rules.is_locked(),
        Wish::Lock => true,
        Wish::Unlock => false,
    };
    if locks {
        locking::lock(around, &mut channel, open, Some(&click.call.user_id)).await?;
    } else {
        locking::unlock(around, &mut channel, open).await?;
    }
    follow_access(around, &mut channel, open).await?;
    Ok(locks)
}
