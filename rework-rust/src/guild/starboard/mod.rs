//! `/api/dashboard/guilds/{guild_id}/starboard`: the messages the members
//! voted for. Saving the settings and taking a message off change Discord: the
//! bot does it. All of it is the server's own, even inside a network.
pub mod gallery;
pub mod overview;
mod settings;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{common::format::iso_date, discord::identities, entities::starboard_entry::Model};

/// The module, and its section.
const STARBOARD: &str = "starboard";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The messages as the dashboard reads them.
async fn shown(db: &ADb, guild_id: &str, entries: &[Model]) -> Result<Vec<Value>, DbErr> {
    let authors = identities::once_each(entries.iter().map(|entry| entry.author_id.as_str()));
    let known = identities::of_members(db, guild_id, &authors, PICTURE).await?;
    let address = |channel_id: &str, message_id: &str| {
        format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
    };
    let written = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
    Ok(entries
        .iter()
        .map(|entry| {
            let (name, picture) = identities::shown_of(&known, &entry.author_id);
            let star = written(&entry.star_channel_id).zip(written(&entry.star_message_id));
            json!({
                "id": entry.id,
                "channelId": entry.channel_id,
                "authorId": entry.author_id,
                "authorName": name,
                "avatarUrl": picture,
                "excerpt": entry.excerpt,
                "imageUrl": entry.image_url,
                "upvotes": entry.upvotes,
                "downvotes": entry.downvotes,
                "score": entry.score,
                "peakScore": entry.peak_score,
                "onBoard": entry.star_message_id.is_some(),
                "blocked": entry.blocked_at.is_some(),
                "createdAt": iso_date(&entry.created_at),
                "postedAt": entry.posted_at.as_ref().map(iso_date),
                "messageUrl": address(&entry.channel_id, &entry.message_id),
                "starUrl": star.map(|(channel_id, message_id)| address(&channel_id, &message_id)),
            })
        })
        .collect())
}
