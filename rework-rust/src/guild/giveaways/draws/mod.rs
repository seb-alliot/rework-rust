//! The draws themselves: starting one, ending it, drawing again and removing it, and
//! the announcement each step writes on Discord; and what a member does with its buttons.
// Bot: giveawayService.ts, giveawayBonusService.ts and giveawayConditionLabels.ts.
mod announcement;
mod approval;
mod asked;
mod blocked_members;
mod checking;
mod closing;
mod counted;
mod departures;
mod drawing;
mod due;
mod eligibility;
mod entering;
mod entrants;
mod launch;
mod linked_accounts;
mod look;
mod new_winner;
mod prizes;
mod refreshing;
mod removal;
mod server_conditions;
mod server_texts;
mod shown_conditions;
mod starting;
mod topgg;

pub use approval::approve;
pub use asked::Asked;
pub use blocked_members::{block, let_back_in};
pub use checking::check;
pub use closing::{end, end_draw};
pub use departures::leave_draws;
pub use due::end_due;
pub use entering::enter_or_leave;
pub use entrants::{list as list_entrants, remove as remove_entrant, shown_to_members};
pub use launch::launch;
pub use new_winner::{draw_again, draw_one_more};
pub(super) use refreshing::refresh;
pub use removal::remove;
pub use starting::start;

use runique::{
    prelude::*,
    tokio::sync::{Mutex, MutexGuard},
    translation::t,
};

use super::{Doing, enter};
use base_database::data_server::data_server;
use base_discord::{
    DiscordError,
    requests::messages::{self, Mentions, Message},
    server_content::channels,
};
use base_web::response::Failure;
use entities_community_life::giveaway::{Entity, Model};
use guild_core::access::InGuild;

/// Whose turn it is to write an announcement. An open draw written again while it ends
/// would otherwise get back the button to enter.
static TURNS: [Mutex<()>; 16] = [const { Mutex::const_new(()) }; 16];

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

/// The draw of the server named so.
pub async fn named(db: &ADb, guild_id: &str, giveaway_id: &str) -> Result<Option<Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(Entity => Id eq giveaway_id, GuildId eq data_id)
        .first(db)
        .await
}

/// The server a draw is held on. Its row names another one in a network: the one whose
/// data they share.
pub async fn held_on(draw: &Model) -> Result<String, DiscordError> {
    let channel = channels::read(&draw.channel_id).await?;
    let server = channel.and_then(|channel| channel.guild_id);
    Ok(server.unwrap_or_else(|| draw.guild_id.clone()))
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
    let _turn = turn_of(&draw.id).await;
    write_in_turn(draw, message).await;
}

async fn turn_of(giveaway_id: &str) -> MutexGuard<'static, ()> {
    let sum = giveaway_id.bytes().fold(0_usize, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(usize::from(byte))
    });
    TURNS[sum % TURNS.len()].lock().await
}

/// [`write_over`] for who already waited for [`turn_of`] the draw.
async fn write_in_turn(draw: &Model, message: Message) {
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
