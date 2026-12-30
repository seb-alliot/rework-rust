//! `/api/dashboard/guilds/{guild_id}/suggestions`: what the members suggest.
//!
//! Every vote and every decision draws the message of a suggestion again on Discord.
mod author_notice;
pub mod creation;
pub mod decisions;
pub mod formulaires;
pub mod history;
mod message_search;
pub mod module_switch;
pub mod overview;
mod public_message;
mod routes;
pub mod settings_changes;
pub mod staff_actions;
mod status;
mod submission_rules;
pub mod voters;
pub mod votes;

pub use message_search::PublicMessage;
pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;
use sea_query::Func;
pub use status::WAITING_COLOR;

use base_discord_people::identities;
use base_writing::format::{is_discord_id, iso_date};
use entities_community_life::suggestion::{Column, Entity};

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

/// A suggestion as the dashboard needs it. Those who voted are counted by the
/// database, not brought here.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Listed {
    id: String,
    user_id: String,
    username: String,
    title: Option<String>,
    category: Option<String>,
    content: String,
    status: String,
    channel_id: Option<String>,
    message_id: Option<String>,
    thread_id: Option<String>,
    response_text: Option<String>,
    responded_by_id: Option<String>,
    responded_at: Option<NaiveDateTime>,
    #[sea_orm(from_expr = "how_many(Column::Upvoters)")]
    upvotes: Option<i32>,
    #[sea_orm(from_expr = "how_many(Column::Downvoters)")]
    downvotes: Option<i32>,
    threshold_reached_at: Option<NaiveDateTime>,
    xp_granted: i32,
    coins_granted: i32,
    created_at: NaiveDateTime,
}

/// The length of a list the row keeps; nothing for a list never written.
fn how_many(list: Column) -> Expr {
    Func::cust("cardinality").arg(Expr::col(list)).into()
}

/// The suggestions as the dashboard reads them: how many voted rather than
/// who, and the present names of the author and of who decided.
async fn suggestions_as_json(
    db: &ADb,
    guild_id: &str,
    suggestions: Vec<Listed>,
) -> Result<Vec<ShownSuggestion>, DbErr> {
    let involved = suggestions.iter().flat_map(|suggestion| {
        let decided_by = suggestion.responded_by_id.as_deref();
        let decided_by = decided_by.filter(|id| is_discord_id(id));
        [Some(suggestion.user_id.as_str()), decided_by]
    });
    let user_ids = identities::once_each(involved.flatten());
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await?;
    let votes = |voters: Option<i32>| voters.map_or(0, |voters| voters.unsigned_abs() as usize);
    let address = |place: Option<String>| place.filter(|place| !place.is_empty());
    Ok(suggestions
        .into_iter()
        .map(|suggestion| {
            let (name, picture) = identities::name_and_picture(&known, &suggestion.user_id);
            let decided_by = suggestion.responded_by_id.as_deref();
            let decided_by = decided_by.and_then(|id| identities::name_and_picture(&known, id).0);
            let message = address(suggestion.channel_id).zip(address(suggestion.message_id));
            let message = message.map(|(channel_id, message_id)| {
                format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
            });
            let thread = address(suggestion.thread_id)
                .map(|id| format!("https://discord.com/channels/{guild_id}/{id}"));
            ShownSuggestion {
                id: suggestion.id,
                user_id: suggestion.user_id,
                username: name.map_or(suggestion.username, String::from),
                avatar_url: picture.map(String::from),
                title: suggestion.title,
                category: suggestion.category,
                content: suggestion.content,
                status: suggestion.status,
                response_text: suggestion.response_text,
                responded_by_id: suggestion.responded_by_id,
                responded_by_name: decided_by.map(String::from),
                responded_at: suggestion.responded_at.as_ref().map(iso_date),
                upvotes: votes(suggestion.upvotes),
                downvotes: votes(suggestion.downvotes),
                created_at: iso_date(&suggestion.created_at),
                message_url: message,
                thread_url: thread,
                threshold_reached_at: suggestion.threshold_reached_at.as_ref().map(iso_date),
                rewarded: ShownSuggestionRewarded {
                    xp: suggestion.xp_granted,
                    coins: suggestion.coins_granted,
                },
            }
        })
        .collect())
}
