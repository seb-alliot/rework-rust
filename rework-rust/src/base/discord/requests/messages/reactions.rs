//! The reactions to a message.
use reqwest::Method;

use super::{checked_id, path_of};
use crate::{
    DiscordError, Refusal,
    requests::api::{as_bot, change_at},
    server_content::{emojis::PartialEmoji, server::User},
};

/// Reacts as the bot. `emoji` is written as in a message. The refusal tells an
/// unknown emoji (10014) from a missing right (50001, 50013), a full message
/// (30010) and an author who blocked the bot (90001).
pub async fn react(channel_id: &str, message_id: &str, emoji: &str) -> Result<(), Refusal> {
    let reaction = reaction_of(channel_id, message_id, emoji)?;
    change_at(Method::PUT, &format!("{reaction}/@me"), "").await
}

/// Up to `most` accounts who reacted with `emoji`, a hundred at the most, those after
/// `after` when there are more.
pub async fn who_reacted(
    channel_id: &str,
    message_id: &str,
    emoji: &str,
    most: u8,
    after: Option<&str>,
) -> Result<Vec<User>, DiscordError> {
    let reaction = reaction_of(channel_id, message_id, emoji)?;
    let start = match after {
        Some(id) => format!("&after={}", checked_id(id)?),
        None => String::new(),
    };
    let most = most.clamp(1, 100);
    as_bot(&format!("{reaction}?limit={most}{start}")).await
}

fn reaction_of(channel_id: &str, message_id: &str, emoji: &str) -> Result<String, DiscordError> {
    let emoji = PartialEmoji::written(emoji).ok_or(DiscordError::Refused(400))?;
    Ok(format!(
        "{}/reactions/{}",
        path_of(channel_id, message_id)?,
        emoji.in_address()
    ))
}
