//! The bets made with the points of the clans, from `/paris` to the verdict.
// Bot: clanBetService.ts.
pub mod buttons;
pub mod command;
pub mod referees;

use base_discord::requests::messages::Message;
use discord_shared::checks::failures::Failed;
use guild_clans::bets::{verdict::Question, words::Stopped};

/// What the member is told, whether it was done or not.
fn told(done: Result<String, Stopped>) -> Result<Message, Failed> {
    match done {
        Ok(text) | Err(Stopped::Said(text)) => Ok(Message::text(text)),
        Err(Stopped::Database(error)) => Err(error.into()),
    }
}

/// [`told`] for what asks the member something first.
fn asked(question: Result<Question, Stopped>) -> Result<Message, Failed> {
    match question {
        Ok(question) => Ok(Message::text(question.text).with_components(question.parts)),
        Err(stopped) => told(Err(stopped)),
    }
}
