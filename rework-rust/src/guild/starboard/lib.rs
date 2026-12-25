//! `/api/dashboard/guilds/{guild_id}/starboard`: the messages the members
//! voted for. Saving the settings and taking a message off change Discord: the
//! bot does it. All of it is the server's own, even inside a network.
pub mod formulaires;
pub mod gallery;
pub mod overview;
mod routes;
mod settings;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use base::{common::writing::format::iso_date, discord::people::identities};
use entities_progression::starboard_entry::Model;

/// The module, and its section.
const STARBOARD: &str = "starboard";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEntry {
    pub id: String,
    pub channel_id: String,
    pub author_id: String,
    pub author_name: Option<String>,
    pub avatar_url: Option<String>,
    pub excerpt: Option<String>,
    pub image_url: Option<String>,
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

/// The messages as the dashboard reads them.
async fn entries_as_json(
    db: &ADb,
    guild_id: &str,
    entries: &[Model],
) -> Result<Vec<ShownEntry>, DbErr> {
    let authors = identities::once_each(entries.iter().map(|entry| entry.author_id.as_str()));
    let known = identities::of_members(db, guild_id, &authors, PICTURE).await?;
    let address = |channel_id: &str, message_id: &str| {
        format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
    };
    let written = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
    Ok(entries
        .iter()
        .map(|entry| {
            let (name, picture) = identities::name_and_picture(&known, &entry.author_id);
            let star = written(&entry.star_channel_id).zip(written(&entry.star_message_id));
            ShownEntry {
                id: entry.id.clone(),
                channel_id: entry.channel_id.clone(),
                author_id: entry.author_id.clone(),
                author_name: name.map(String::from),
                avatar_url: picture.map(String::from),
                excerpt: entry.excerpt.clone(),
                image_url: entry.image_url.clone(),
                upvotes: entry.upvotes,
                downvotes: entry.downvotes,
                score: entry.score,
                peak_score: entry.peak_score,
                on_board: entry.star_message_id.is_some(),
                blocked: entry.blocked_at.is_some(),
                created_at: iso_date(&entry.created_at),
                posted_at: entry.posted_at.as_ref().map(iso_date),
                message_url: address(&entry.channel_id, &entry.message_id),
                star_url: star.map(|(channel_id, message_id)| address(&channel_id, &message_id)),
            }
        })
        .collect())
}
