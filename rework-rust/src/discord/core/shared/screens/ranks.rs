//! The place of a member in a leaderboard (`rankEmoji` in the bot).
use base_discord::server_content::emojis::Emojis;

/// A medal for the first three.
pub fn place(emojis: &Emojis, rank: i64) -> String {
    match rank {
        1..=3 => emojis.draw(&format!(":rank{rank}:")),
        _ => format!("**#{rank}**"),
    }
}
