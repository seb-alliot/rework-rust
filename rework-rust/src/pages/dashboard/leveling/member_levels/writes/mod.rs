//! What the page changes. The bot saves the settings: a new curve gives the members
//! other levels, and their roles with them. It also makes the channel and gives the
//! roles; the rewards and the bonus of the clan are written here.
mod channel_and_rewards;
mod tab;

use base::{bot::relay::Refusal, common::web::response::Failure};
use pages_core::dashboard::shared::answers::refusal_texts;

pub use channel_and_rewards::{
    add_reward, change_resync, create_channel, create_channel_at_start, draw_multipliers,
    read_resync, remove_reward,
};
pub use tab::{resume, save};

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}
