//! The draws themselves: starting one, ending it, drawing again and removing it, and
//! the announcement each step writes on Discord.
// Bot: giveawayService.ts, giveawayBonusService.ts and giveawayConditionLabels.ts.
mod announcement;
mod asked;
mod blocked_members;
mod closing;
mod counted;
mod drawing;
mod eligibility;
mod entrants;
mod launch;
mod look;
mod new_winner;
mod prizes;
mod refreshing;
mod removal;
mod shown_conditions;

pub use blocked_members::{block, let_back_in};
pub use closing::end;
pub use entrants::{list as list_entrants, remove as remove_entrant};
pub use launch::launch;
pub use new_winner::draw_again;
pub(super) use refreshing::refresh;
pub use removal::remove;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, enter};
use base_discord::requests::messages::{self, Mentions, Message};
use base_web::response::Failure;
use entities_community_life::giveaway::{Entity, Model};
use guild_core::access::InGuild;

#[derive(Deserialize)]
pub struct DrawInPath {
    giveaway_id: String,
}

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

fn missing() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.public_giveaway_not_found")
}

/// The draw named, for who may do that to the draws of the server; one of another
/// server isn't found.
async fn draw_of(
    db: &ADb,
    member: &InGuild,
    doing: Doing,
    giveaway_id: &str,
) -> Result<Model, Failure> {
    let data_id = enter(db, member, doing).await?;
    search!(Entity => Id eq giveaway_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(missing)
}

/// Says `text` where the draw is held. The winners are notified, never a role nor
/// everyone.
async fn say(channel_id: &str, text: &str) {
    let message = Message::text(text).notifying(Mentions::Members);
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, channel_id, "annonce de giveaway non envoyée");
    }
}

/// Writes `message` over the announcement of the draw, if it is still there.
async fn write_over(draw: &Model, message: Message) {
    let Some(message_id) = draw.message_id.as_deref() else {
        return;
    };
    let message = message.notifying(Mentions::Members);
    if let Err(error) = messages::edit(&draw.channel_id, message_id, &message).await {
        tracing::warn!(%error, message_id, "annonce de giveaway non réécrite");
    }
}

/// The members named, each notified where the text is posted.
fn mentions(user_ids: &[String]) -> String {
    let named: Vec<String> = user_ids.iter().map(|id| format!("<@{id}>")).collect();
    named.join(", ")
}
