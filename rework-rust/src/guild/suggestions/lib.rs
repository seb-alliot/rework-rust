//! `/api/dashboard/guilds/{guild_id}/suggestions`: what the members suggest.
//!
//! Deciding, removing and saving the settings redraw messages on Discord: the
//! bot does it.
pub mod formulaires;
pub mod history;
pub mod overview;
mod routes;
pub mod voters;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    common::writing::format::{is_discord_id, iso_date},
    discord::people::identities,
};
use entities_community_life::suggestion::Model;

/// The module, and its section.
const SUGGESTIONS: &str = "suggestions";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

const PENDING: &str = "PENDING";
/// What the staff may have decided.
const DECIDED: [&str; 4] = ["APPROVED", "IN_PROGRESS", "REJECTED", "IMPLEMENTED"];
/// The decisions in favor of the author.
const ACCEPTED: [&str; 3] = ["APPROVED", "IN_PROGRESS", "IMPLEMENTED"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSuggestion {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub title: Option<String>,
    pub category: Option<String>,
    pub content: String,
    pub status: String,
    pub response_text: Option<String>,
    pub responded_by_id: Option<String>,
    pub responded_by_name: Option<String>,
    pub responded_at: Option<String>,
    pub upvotes: usize,
    pub downvotes: usize,
    pub created_at: String,
    pub message_url: Option<String>,
    pub thread_url: Option<String>,
    pub threshold_reached_at: Option<String>,
    pub rewarded: ShownSuggestionRewarded,
}

#[derive(Serialize)]
pub struct ShownSuggestionRewarded {
    pub xp: i32,
    pub coins: i32,
}

/// The suggestions as the dashboard reads them: how many voted rather than
/// who, and the present names of the author and of who decided.
async fn suggestions_as_json(
    db: &ADb,
    guild_id: &str,
    suggestions: &[Model],
) -> Result<Vec<ShownSuggestion>, DbErr> {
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
            let (name, picture) = identities::name_and_picture(&known, &suggestion.user_id);
            let decided_by = suggestion.responded_by_id.as_deref();
            let decided_by = decided_by.and_then(|id| identities::name_and_picture(&known, id).0);
            let message = address(&suggestion.channel_id).zip(address(&suggestion.message_id));
            let message = message.map(|(channel_id, message_id)| {
                format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
            });
            let thread = address(&suggestion.thread_id)
                .map(|id| format!("https://discord.com/channels/{guild_id}/{id}"));
            ShownSuggestion {
                id: suggestion.id.clone(),
                user_id: suggestion.user_id.clone(),
                username: name.unwrap_or(&suggestion.username).to_string(),
                avatar_url: picture.map(String::from),
                title: suggestion.title.clone(),
                category: suggestion.category.clone(),
                content: suggestion.content.clone(),
                status: suggestion.status.clone(),
                response_text: suggestion.response_text.clone(),
                responded_by_id: suggestion.responded_by_id.clone(),
                responded_by_name: decided_by.map(String::from),
                responded_at: suggestion.responded_at.as_ref().map(iso_date),
                upvotes: votes(&suggestion.upvoters),
                downvotes: votes(&suggestion.downvoters),
                created_at: iso_date(&suggestion.created_at),
                message_url: message.clone(),
                thread_url: thread.clone(),
                threshold_reached_at: suggestion.threshold_reached_at.as_ref().map(iso_date),
                rewarded: ShownSuggestionRewarded {
                    xp: suggestion.xp_granted,
                    coins: suggestion.coins_granted,
                },
            }
        })
        .collect())
}
