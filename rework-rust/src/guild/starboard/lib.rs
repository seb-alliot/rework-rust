//! `/api/dashboard/guilds/{guild_id}/starboard`: the messages the members
//! voted for. All of it is the server's own, even inside a network. `discord_starboard`
//! calls the rest: counting the votes, showing the messages, who is there the most often.
mod board_copy;
pub mod board_messages;
pub mod changes;
pub mod emojis;
mod featuring;
pub mod formulaires;
pub mod gallery;
mod guards;
pub mod kept_settings;
pub mod overview;
mod publishing;
pub mod recount;
mod routes;
mod sent_settings;
mod settings;
pub mod standings;
mod votes;
pub mod withdrawal;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::*;

use base_discord_people::identities;
use base_writing::format::iso_date;
use entities_progression::starboard_entry::Model;

/// The module, and its section.
const STARBOARD: &str = "starboard";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEntry<'a> {
    pub id: &'a str,
    pub channel_id: &'a str,
    pub author_id: &'a str,
    pub author_name: Option<String>,
    pub avatar_url: Option<String>,
    pub excerpt: Option<&'a str>,
    pub image_url: Option<&'a str>,
    pub upvotes: i32,
    pub downvotes: i32,
    pub score: i32,
    pub peak_score: i32,
    pub on_board: bool,
    pub blocked: bool,
    pub created_at: String,
    pub posted_at: Option<String>,
    pub message_url: String,
    pub star_url: Option<String>,
}

/// An identifier that was really written.
fn written(id: &Option<String>) -> Option<&str> {
    id.as_deref().filter(|id| !id.is_empty())
}

/// The messages as the dashboard reads them.
async fn entries_as_json<'a>(
    db: &ADb,
    guild_id: &str,
    entries: &'a [Model],
) -> Result<Vec<ShownEntry<'a>>, DbErr> {
    let authors = identities::once_each(entries.iter().map(|entry| entry.author_id.as_str()));
    let known = identities::of_members(db, guild_id, &authors, PICTURE).await?;
    let address = |channel_id: &str, message_id: &str| {
        format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
    };
    Ok(entries
        .iter()
        .map(|entry| {
            let (name, picture) = identities::name_and_picture(&known, &entry.author_id);
            let star = written(&entry.star_channel_id).zip(written(&entry.star_message_id));
            ShownEntry {
                id: &entry.id,
                channel_id: &entry.channel_id,
                author_id: &entry.author_id,
                author_name: name.map(String::from),
                avatar_url: picture.map(String::from),
                excerpt: entry.excerpt.as_deref(),
                image_url: entry.image_url.as_deref(),
                upvotes: entry.upvotes,
                downvotes: entry.downvotes,
                score: entry.score,
                peak_score: entry.peak_score,
                on_board: entry.star_message_id.is_some(),
                blocked: entry.blocked_at.is_some(),
                created_at: iso_date(&entry.created_at),
                posted_at: entry.posted_at.as_ref().map(iso_date),
                message_url: address(&entry.channel_id, &entry.message_id),
                star_url: star.map(|(channel_id, message_id)| address(channel_id, message_id)),
            }
        })
        .collect())
}
