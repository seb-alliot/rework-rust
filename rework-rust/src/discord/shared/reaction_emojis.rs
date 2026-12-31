//! The emoji of a reaction.
use twilight_model::channel::message::EmojiReactionType;

/// The emoji as the settings keep it.
pub fn key_of(emoji: &EmojiReactionType) -> String {
    match emoji {
        EmojiReactionType::Custom { id, .. } => id.to_string(),
        EmojiReactionType::Unicode { name } => name.clone(),
    }
}
