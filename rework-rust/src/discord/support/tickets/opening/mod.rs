//! Opening a ticket: from the panel, with `/ticket open`, or in private messages, and what
//! follows once it is open.
// Bot: ticketService.ts.
pub mod buttons;
pub mod command;
pub mod direct;
mod fields;
mod form;
pub mod opened;
pub mod questions;
mod recording_notice;
pub mod sent;
mod servers_shared;
pub mod suggested_articles;

use runique::{
    prelude::{NaiveDateTime, tracing},
    translation::Lang,
};

use crate::{answers, ticket_here::is_admin};
use base_discord::requests::messages::{Message, components::Component};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::Call,
};
use entities_support::ticket::TicketStatus;
use guild_tickets::{
    cycle::{
        Actor,
        limits::quotas::{GoingOn, OverQuota},
        opening::{NotLetIn, Wanted, open_on_discord},
    },
    setup::settings::TicketSettings,
};

/// Opens the ticket asked for on the server `guild_id`, and tells the member what became of it
/// in the answer they wait for.
// Bot: `executeTicketCreation`.
async fn create(
    call: &Call,
    guild_id: &str,
    settings: &TicketSettings,
    wanted: Wanted<'_>,
) -> Result<(), Failed> {
    let opened = open_on_discord(
        &call.engine,
        (guild_id, settings),
        asker(call),
        is_admin(call),
        wanted,
        recording_notice::show(call, settings),
    );
    let told = opened.await.unwrap_or_else(|why| refusal(why, call.lang));
    conclude(call, told).await
}

fn asker(call: &Call) -> Actor<'_> {
    Actor {
        id: &call.user_id,
        username: &call.user.name,
    }
}

/// Writes `told` over what who asked reads. As a component: once the notice or the articles were
/// shown, Discord takes no plain text there any more.
async fn conclude(call: &Call, told: String) -> Result<(), Failed> {
    let told = Message::components(vec![Component::text(told)]);
    call.edit_answer(&told).await
}

/// Why there is no ticket, as the member is told.
fn refusal(why: NotLetIn, lang: Lang) -> String {
    match why {
        NotLetIn::KeptOut(entry) => answers::kept_out(&entry, lang),
        NotLetIn::OverQuota(over) => quota_reached(&over, lang),
        NotLetIn::Busy => said(lang, "y3_ticket_preparing"),
        NotLetIn::Told(why) => why,
        NotLetIn::Failed(why) => {
            tracing::error!(%why, "ouverture d'un ticket impossible");
            said(lang, "y3_ticket_open_failed")
        }
    }
}

// Bot: `refuseIfQuotaExceeded`.
fn quota_reached(over: &OverQuota, lang: Lang) -> String {
    match over {
        OverQuota::TooSoon(until) => {
            let when = countdown(*until);
            said_with(lang, "y3_ticket_quota_cooldown", &[("when", &when)])
        }
        OverQuota::TooMany { most, hours, until } => {
            let (most, hours, when) = (most.to_string(), hours.to_string(), countdown(*until));
            let about = [("max", &*most), ("hours", &*hours), ("when", &*when)];
            said_with(lang, "y3_ticket_quota_period", &about)
        }
        OverQuota::GoingOn { most, told } => {
            let status = told.as_ref().map(|ticket| &ticket.status);
            match status {
                Some(TicketStatus::Pending) => return said(lang, "y3_ticket_quota_pending"),
                Some(TicketStatus::Queued) => return said(lang, "y3_ticket_quota_queued"),
                _ => {}
            }
            let max = most.to_string();
            match told.as_ref().and_then(place_shown) {
                Some(place) if *most == 1 => {
                    said_with(lang, "y3_ticket_quota_open_one", &[("ticket", &place)])
                }
                Some(place) => {
                    let about = [("max", &*max), ("ticket", &*place)];
                    said_with(lang, "y3_ticket_quota_open_many", &about)
                }
                None => said_with(lang, "y3_ticket_quota_open", &[("max", &max)]),
            }
        }
    }
}

/// Leads to the channel of the ticket: a mention doesn't, on another server.
fn place_shown(ticket: &GoingOn) -> Option<String> {
    let channel_id = ticket.channel_id.as_ref()?;
    Some(match &ticket.staff_server_guild_id {
        Some(guild_id) => format!("https://discord.com/channels/{guild_id}/{channel_id}"),
        None => format!("<#{channel_id}>"),
    })
}

/// How long until then, as Discord counts it down; rounded up, so that it is over once there.
fn countdown(until: NaiveDateTime) -> String {
    let seconds = (until.and_utc().timestamp_millis() + 999).div_euclid(1000);
    format!("<t:{seconds}:R>")
}
