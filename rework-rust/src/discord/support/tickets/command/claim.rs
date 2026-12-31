//! `/ticket claim` and `/ticket info`.
// Bot: ticket.ts, `execute`. It wrote who took the ticket whatever its state and the tickets
// they had already, without unlocking it, nor telling the journal and the automations.
use runique::prelude::{DbErr, tracing};

use crate::{
    answers::{tell, tell_text},
    handling::actor,
    ticket_here::{TicketHere, is_admin},
};
use discord_sanctions::case::panel::Asked;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{Call, CommandCall},
};
use guild_tickets::{
    cycle::{
        finding::home_of,
        limits::quotas::full_load,
        staff_work::claiming::{self, Obstacle},
        success,
    },
    records::journal::{self, Event},
};

pub async fn claim(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !here.is_staff(call) {
        return tell_text(call, "c7_ticket_claim_err_staff_only").await;
    }
    if let Some(why) = refusal(call, here).await? {
        return tell(call, why).await;
    }
    let (ticket, settings, db) = (&here.ticket, &here.settings, &call.engine.db);
    let data_id = &ticket.guild_id;
    let load = full_load(db, data_id, &call.user_id, &call.role_ids, settings).await?;
    if let Some(load) = load.as_ref().filter(|load| load.is_blocking) {
        let (current, most) = (load.current.to_string(), load.most.to_string());
        let values = [("current", current.as_str()), ("max", &most)];
        let why = said_with(call.lang, "y3_ticket_staff_load_block", &values);
        return tell(call, why).await;
    }

    call.answer_later_privately().await?;
    let actor = actor(call);
    let lang = journal::spoken(&call.engine, home_of(ticket)).await;
    let taken = claiming::take(&call.engine, ticket, settings, &lang, &actor).await?;
    let Some(taken) = taken else {
        let why = claiming::taken_first(db, &ticket.id, &call.lang).await?;
        return tell(call, why).await;
    };
    let title = said(lang, "c7_ticket_claim_embed_title");
    let told = said_with(lang, "c7_ticket_claim_embed_desc", &[("userId", actor.id)]);
    let told = success(title, told).await;
    claiming::tell_in_channel(&taken, settings, &lang, &actor, told, None).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &taken, &actor, Event::Claimed).await;

    let mut told = said(call.lang, "c7_ticket_claim_success");
    if let Some(load) = load {
        let (count, most) = ((load.current + 1).to_string(), load.most.to_string());
        let values = [("count", count.as_str()), ("max", &most)];
        told.push('\n');
        told.push_str(&said_with(call.lang, "y3_ticket_staff_load_warn", &values));
    }
    tell(call, told).await
}

/// Why they may not take it, by the rules of the server for a ticket already taken.
async fn refusal(call: &Call, here: &TicketHere) -> Result<Option<String>, DbErr> {
    let (ticket, settings) = (&here.ticket, &here.settings);
    let db = &call.engine.db;
    let obstacle = claiming::obstacle(db, settings, ticket, &call.user_id, is_admin(call)).await?;
    let holder = ticket.claimed_by_id.as_deref().unwrap_or_default();
    let refused = |why: &str| said(call.lang, &format!("c7_ticket_claim_err_{why}"));
    Ok(obstacle.map(|obstacle| match obstacle {
        Obstacle::NotOpen => said(call.lang, "tkr_err_not_open"),
        Obstacle::Held => {
            let holder = [("claimedById", holder)];
            said_with(call.lang, "c7_ticket_claim_err_already_claimed", &holder)
        }
        Obstacle::AlreadyMine => refused("self_claimed"),
        Obstacle::LowerGrade => refused("insufficient_grade"),
    }))
}

/// `/ticket info`: the case of the member who opened the ticket.
pub async fn show_member(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !here.is_staff(call) {
        return tell_text(call, "c7_ticket_info_err_staff_only").await;
    }
    call.answer_later_privately().await?;
    let ticket = &here.ticket;
    let panel = Asked::summary(home_of(ticket), &ticket.user_id);
    match panel.drawn(call).await {
        Ok(panel) => call.edit_answer(&panel).await,
        Err(error) => {
            tracing::error!(%error, "casier du membre non dessiné pour `/ticket info`");
            tell_text(call, "c7_ticket_info_err_failed").await
        }
    }
}
