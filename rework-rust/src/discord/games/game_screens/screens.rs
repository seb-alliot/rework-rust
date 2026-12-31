//! A screen of the game: each says how it is drawn, the rest is the same for all.
use runique::prelude::*;

use crate::{seat::Seat, view::View};
use discord_shared::checks::failures::Failed;
use guild_progression::refusals::Stopped;

/// What a screen needs besides the player (a page, a category, an item) is in the type.
pub trait Screen: Sync {
    /// Reads what it shows, and lays it out.
    fn draw(&self, seat: &Seat<'_>) -> impl Future<Output = Result<View, Stopped>> + Send;

    /// Shows it.
    fn show(&self, seat: &Seat<'_>) -> impl Future<Output = Result<(), Failed>> + Send {
        self.show_after(seat, "")
    }

    /// Shows it with what an action just did, or tells why it can't.
    fn show_after(
        &self,
        seat: &Seat<'_>,
        note: &str,
    ) -> impl Future<Output = Result<(), Failed>> + Send {
        async move {
            match self.draw(seat).await {
                Ok(view) => seat.show(view.with_note(note)).await,
                Err(why) => seat.refuse(why).await,
            }
        }
    }

    /// The end of an action: the screen with what it did, or the reason it was refused.
    fn show_done(
        &self,
        seat: &Seat<'_>,
        done: Result<String, Stopped>,
    ) -> impl Future<Output = Result<(), Failed>> + Send {
        async move {
            match done {
                Ok(note) => self.show_after(seat, &note).await,
                Err(why) => seat.refuse(why).await,
            }
        }
    }
}
