//! What is new in Kotbo: `/dashboard/{guild_id}/updates`.
mod feedback;
mod news_channel;
mod poll_answer;

pub use feedback::Feedback;
pub use news_channel::NewsChannel;
pub use poll_answer::PollAnswer;
