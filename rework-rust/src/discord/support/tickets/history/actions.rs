//! What a member does of an old ticket: having it opened again, or erased for good. The server
//! allows each of them.
use runique::{chrono::Timelike, prelude::tracing};

use super::{erasing, is_closed, own_ticket};
use crate::{
    answers::{self, tell, tell_text},
    handling::{actor, delete::lock_message},
    ticket_here::TicketHere,
};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use guild_core::provisioning::UnderWay;
use guild_tickets::{
    cycle::{
        NotDone,
        ending::restoring::{self, Origin},
        failure,
        finding::home_of,
        limits::quotas::OverQuota,
        opening::kept_out,
        staff_work::buttons::is_kept,
        success,
    },
    records::journal::{self, DANGER, Event},
};

/// « Open again », under an old ticket.
pub async fn restore(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = own_ticket(call).await? else {
        return Ok(());
    };
    let TicketHere {
        ticket, settings, ..
    } = here;
    let (db, lang) = (&call.engine.db, call.lang);
    if !settings.ticket_self_reopen_enabled {
        return tell_text(call, "y3_ticket_self_reopen_off").await;
    }
    // Being kept from new tickets only closes the old ones when the staff wanted it.
    let kept_out = kept_out(db, &ticket.guild_id, &call.user_id).await?;
    if let Some(entry) = kept_out.filter(|entry| !entry.allow_reopen) {
        return tell(call, answers::kept_out(&entry, lang)).await;
    }
    if let Some(why) = restoring::refusal(&ticket, &settings, &lang) {
        return tell(call, format!("⏳ {why}")).await;
    }
    // Held to the end: a second click would make another channel, and one more ticket than
    // the member may have.
    let turn = format!("ticket:{}:{}", home_of(&ticket), call.user_id);
    let Some(_opening) = UnderWay::start(&turn) else {
        return tell_text(call, "y3_ticket_preparing").await;
    };
    if let Some(over) = restoring::over_quota(db, &ticket, &settings, &lang).await? {
        return tell(call, why_later(call, over)).await;
    }

    call.update_later().await?;
    let actor = actor(call);
    let most = restoring::most(&ticket, &settings, &lang);
    let restored = restoring::restore(&call.engine, ticket, &settings, &actor, Origin::Member);
    let ticket = match restored.await {
        Ok(ticket) => ticket,
        Err(why) => {
            tracing::error!(%why, "ticket non réouvert par son auteur");
            let why = match why {
                NotDone::Refused(why) => why,
                NotDone::Failed(_) => said(lang, "y3_ticket_generic_error"),
            };
            let told = failure(said(lang, "y3_ticket_reopen_failed"), why).await;
            return show_only(call, told).await;
        }
    };
    let spoken = journal::spoken(&call.engine, home_of(&ticket)).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &spoken, &ticket, &actor, Event::Reopened).await;

    let channel = [(
        "channelId",
        ticket.channel_id.as_deref().unwrap_or_default(),
    )];
    let place = said_with(lang, "y3_ticket_self_reopened_desc", &channel);
    let used = ticket.restore_count.to_string();
    let used = match most {
        Some(most) => {
            let most = most.to_string();
            let values = [("used", used.as_str()), ("max", &most)];
            said_with(lang, "y3_ticket_reopen_used_max", &values)
        }
        None => said_with(lang, "y3_ticket_reopen_used", &[("used", &used)]),
    };
    let title = said(lang, "y3_ticket_reopened_title");
    let told = success(title, format!("{place}\n\n{used}")).await;
    show_only(call, told).await
}

/// What a member who has as many tickets as they may is told.
fn why_later(call: &ComponentCall, over: OverQuota) -> String {
    let lang = call.lang;
    let until = match over {
        OverQuota::GoingOn { told, .. } => {
            let channel_id = told.and_then(|ticket| ticket.channel_id);
            let named = match channel_id {
                Some(channel_id) => format!("<#{channel_id}>"),
                None => said(lang, "y3_ticket_pending_request_ref"),
            };
            return said_with(lang, "y3_ticket_reopen_busy", &[("ref", &named)]);
        }
        OverQuota::TooSoon(until) | OverQuota::TooMany { until, .. } => until.and_utc(),
    };
    // The second it is over, not the one before.
    let seconds = until.timestamp() + i64::from(until.nanosecond() > 0);
    let when = format!("<t:{seconds}:R>");
    said_with(lang, "y3_ticket_reopen_later", &[("when", &when)])
}

/// « Delete for good »: asks once more, since nothing brings it back.
pub async fn ask_to_erase(call: &ComponentCall) -> Result<(), Failed> {
    let Some(TicketHere { ticket, .. }) = to_erase(call).await? else {
        return Ok(());
    };
    let text = |name: &str| said(call.lang, &format!("y3_ticket_{name}"));
    let reason = match ticket.reason.as_str() {
        "" => text("no_reason"),
        reason => reason.to_string(),
    };
    let asked = Embed {
        title: text("delete_confirm_title"),
        description: Some(format!("**{reason}**\n\n{}", text("delete_confirm_desc"))),
        color: DANGER,
        ..Embed::default()
    };
    let name = format!("ticket:hist_delconf:{}", ticket.id);
    let confirm = Button::new(Style::Danger, name, text("btn_confirm_delete"));
    let cancel = Button::new(Style::Secondary, "ticket:hist_back", text("btn_cancel"));
    let buttons = Component::buttons(vec![confirm.with_emoji("🗑️"), cancel]);
    call.update(Message::embed(asked).with_components(vec![buttons]))
        .await
}

/// The same, confirmed.
pub async fn erase(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = to_erase(call).await? else {
        return Ok(());
    };
    call.update_later().await?;
    let (ticket, lang) = (&here.ticket, call.lang);
    let is_erased = match erasing::erase(&call.engine.db, ticket).await {
        Ok(is_erased) => is_erased,
        Err(error) => {
            tracing::error!(%error, ticket_id = %ticket.id, "ticket non effacé par son auteur");
            false
        }
    };
    if !is_erased {
        let title = said(lang, "y3_ticket_delete_failed");
        let told = failure(title, said(lang, "y3_ticket_delete_failed_desc")).await;
        return show_only(call, told).await;
    }
    let actor = actor(call);
    let spoken = journal::spoken(&call.engine, home_of(ticket)).await;
    erasing::remove_channel(ticket, spoken, actor.username).await;
    let log_channel = here.settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &spoken, ticket, &actor, Event::Deleted(None)).await;
    let title = said(lang, "y3_ticket_deleted_title");
    let told = success(title, said(lang, "y3_ticket_deleted_desc")).await;
    show_only(call, told).await
}

/// The ticket of the button, when its member may erase it; else they are told why not.
async fn to_erase(call: &ComponentCall) -> Result<Option<TicketHere>, Failed> {
    let Some(here) = own_ticket(call).await? else {
        return Ok(None);
    };
    let why = if !here.settings.ticket_self_delete_enabled {
        said(call.lang, "y3_ticket_self_delete_off")
    } else if !is_closed(&here.ticket) {
        // Bot: an old list still erased a ticket opened again since.
        said(call.lang, "c7_ticket_reopen_err_not_closed")
    } else if is_kept(&here.ticket) {
        lock_message(&here.ticket, call.lang)
    } else {
        return Ok(Some(here));
    };
    tell(call, why).await?;
    Ok(None)
}

/// Writes `told` over the ticket shown, without any button left.
async fn show_only(call: &ComponentCall, told: Embed) -> Result<(), Failed> {
    let told = Message::embed(told).with_components(Vec::new());
    call.edit_answer(&told).await
}
