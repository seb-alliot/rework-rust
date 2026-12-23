//! `/api/dashboard/guilds/{guild_id}/suggestions`: what the members suggest.
//!
//! Deciding, removing and saving the settings redraw messages on Discord: the
//! bot does it.
pub mod history;
pub mod overview;
pub mod voters;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    common::format::{is_discord_id, iso_date},
    discord::identities,
    entities::suggestion::Model,
};

/// The module, and its section.
const SUGGESTIONS: &str = "suggestions";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

const PENDING: &str = "PENDING";
/// What the staff may have decided.
const DECIDED: [&str; 4] = ["APPROVED", "IN_PROGRESS", "REJECTED", "IMPLEMENTED"];
/// The decisions in favor of the author.
const ACCEPTED: [&str; 3] = ["APPROVED", "IN_PROGRESS", "IMPLEMENTED"];

/// The suggestions as the dashboard reads them: how many voted rather than
/// who, and the present names of the author and of who decided.
async fn shown(db: &ADb, guild_id: &str, suggestions: &[Model]) -> Result<Vec<Value>, DbErr> {
    let involved = suggestions.iter().flat_map(|suggestion| {
        let decided_by = suggestion.responded_by_id.as_deref();
        let decided_by = decided_by.filter(|id| is_discord_id(id));
        [Some(suggestion.user_id.as_str()), decided_by]
    });
    let user_ids = identities::once_each(involved.flatten());
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await?;
    let votes = |voters: &Option<Vec<String>>| voters.as_ref().map_or(0, Vec::len);
    let address = |place: &Option<String>| place.clone().filter(|place| !place.is_empty());
    Ok(suggestions
        .iter()
        .map(|suggestion| {
            let (name, picture) = identities::shown_of(&known, &suggestion.user_id);
            let decided_by = suggestion.responded_by_id.as_deref();
            let decided_by = decided_by.and_then(|id| identities::shown_of(&known, id).0);
            let message = address(&suggestion.channel_id).zip(address(&suggestion.message_id));
            let message = message.map(|(channel_id, message_id)| {
                format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
            });
            let thread = address(&suggestion.thread_id)
                .map(|id| format!("https://discord.com/channels/{guild_id}/{id}"));
            json!({
                "id": suggestion.id,
                "userId": suggestion.user_id,
                "username": name.unwrap_or(&suggestion.username),
                "avatarUrl": picture,
                "title": suggestion.title,
                "category": suggestion.category,
                "content": suggestion.content,
                "status": suggestion.status,
                "responseText": suggestion.response_text,
                "respondedById": suggestion.responded_by_id,
                "respondedByName": decided_by,
                "respondedAt": suggestion.responded_at.as_ref().map(iso_date),
                "upvotes": votes(&suggestion.upvoters),
                "downvotes": votes(&suggestion.downvoters),
                "createdAt": iso_date(&suggestion.created_at),
                "messageUrl": message,
                "threadUrl": thread,
                "thresholdReachedAt": suggestion.threshold_reached_at.as_ref().map(iso_date),
                "rewarded": { "xp": suggestion.xp_granted, "coins": suggestion.coins_granted },
            })
        })
        .collect())
}
