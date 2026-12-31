//! What the buttons of a case do, and those that open one under a log or a sanction.
// Bot: interactionHandler.ts, `parseUserCaseRoute` and what follows it.
use runique::prelude::tracing;
use twilight_model::channel::message::MessageFlags;

use super::{Section, panel::Asked};
use crate::notes;
use base_discord::{requests::messages::Message, server_content::server};
use base_writing::sent_values::leading_number;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    sending::calls::{Call, ComponentCall},
};
use guild_moderation::{applied_sanctions::revoked, bot_texts::said};

pub const OPEN: &str = "case:open:";
/// The member, the section, then the page.
pub const REFRESH: &str = "case:refresh:";
pub const PREVIOUS: &str = "case:prev:";
pub const NEXT: &str = "case:next:";
pub const CLOSE: &str = "case:close:";
/// A menu of the older panels: the member, then the page.
pub const CHOSEN_SECTION: &str = "case:section:";
pub const NOTE: &str = "case:note:";
/// The member, the sanction, then the page.
pub const REVOKE: &str = "case:revoke:";

/// The server of the call, for who may moderate there; tells the others why not.
async fn allowed(call: &Call) -> Result<Option<&str>, Failed> {
    let refusal = match call.guild_id.as_deref() {
        None => "x2_ih_case_server_only",
        Some(guild_id) if may_moderate(call, guild_id).await? => return Ok(Some(guild_id)),
        Some(_) => "x2_ih_case_no_permission",
    };
    let refusal = Message::text(said(call.lang, refusal, &[]));
    call.answer_privately(&refusal).await?;
    Ok(None)
}

/// What the button is about, its `prefix` left out; `None` without a member.
fn parts_of<'a>(call: &'a ComponentCall, prefix: &str) -> Option<(&'a str, Vec<&'a str>)> {
    let mut parts = call.custom_id.strip_prefix(prefix)?.split(':');
    let user_id = parts.next().filter(|id| !id.is_empty())?;
    Some((user_id, parts.collect()))
}

fn page_in(parts: &[&str], place: usize) -> u64 {
    let page = parts.get(place).and_then(|page| leading_number(page));
    page.and_then(|page| u64::try_from(page).ok()).unwrap_or(0)
}

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let Some((user_id, _)) = parts_of(call, OPEN) else {
        return Ok(());
    };
    show(call, user_id, Section::Summary, 0).await
}

pub async fn refresh(call: &ComponentCall) -> Result<(), Failed> {
    turn(call, REFRESH, |page| page).await
}

pub async fn previous(call: &ComponentCall) -> Result<(), Failed> {
    turn(call, PREVIOUS, |page| page.saturating_sub(1)).await
}

pub async fn next(call: &ComponentCall) -> Result<(), Failed> {
    turn(call, NEXT, |page| page.saturating_add(1)).await
}

async fn turn(call: &ComponentCall, prefix: &str, to: fn(u64) -> u64) -> Result<(), Failed> {
    let Some((user_id, parts)) = parts_of(call, prefix) else {
        return Ok(());
    };
    let section = match parts.first() {
        None | Some(&"") => Section::default(),
        Some(name) => match Section::named(name) {
            Some(section) => section,
            None => return Ok(()),
        },
    };
    show(call, user_id, section, to(page_in(&parts, 1))).await
}

pub async fn choose_section(call: &ComponentCall) -> Result<(), Failed> {
    let Some((user_id, parts)) = parts_of(call, CHOSEN_SECTION) else {
        return Ok(());
    };
    let chosen = call.values.first().and_then(|name| Section::named(name));
    show(
        call,
        user_id,
        chosen.unwrap_or_default(),
        page_in(&parts, 0),
    )
    .await
}

async fn show(
    call: &ComponentCall,
    user_id: &str,
    section: Section,
    page: u64,
) -> Result<(), Failed> {
    let Some(guild_id) = allowed(call).await? else {
        return Ok(());
    };
    begin(call).await?;
    let asked = Asked {
        guild_id,
        user_id,
        section,
        page,
    };
    render(call, asked).await
}

/// Reading a case may take longer than Discord waits. Only a private message is written
/// over: a log or a card everybody sees stays, and the case opens beside it.
async fn begin(call: &ComponentCall) -> Result<(), Failed> {
    let flags = call.message.as_ref().and_then(|message| message.flags);
    if flags.is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL)) {
        call.update_later().await
    } else {
        call.answer_later_privately().await
    }
}

async fn render(call: &ComponentCall, asked: Asked<'_>) -> Result<(), Failed> {
    let panel = asked.drawn(call).await?;
    call.edit_answer(&panel).await
}

pub async fn close(call: &ComponentCall) -> Result<(), Failed> {
    if allowed(call).await?.is_none() {
        return Ok(());
    }
    let closed = said(call.lang, "x2_ih_case_closed", &[]);
    call.update(Message::text(closed).with_components(Vec::new()))
        .await
}

pub async fn write_note(call: &ComponentCall) -> Result<(), Failed> {
    let Some((user_id, _)) = parts_of(call, NOTE) else {
        return Ok(());
    };
    let Some(guild_id) = allowed(call).await? else {
        return Ok(());
    };
    let name = match server::ask_user(user_id).await {
        Ok(Some(account)) => account.username,
        _ => said(call.lang, "x2_ih_case_user_fallback", &[]),
    };
    notes::open(call, guild_id, user_id, &name).await
}

/// Lifts a sanction that still runs, on Discord then in the record.
pub async fn revoke(call: &ComponentCall) -> Result<(), Failed> {
    let Some((user_id, parts)) = parts_of(call, REVOKE) else {
        return Ok(());
    };
    let Some(sanction_id) = parts.first().filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    let Some(guild_id) = allowed(call).await? else {
        return Ok(());
    };
    begin(call).await?;
    let tag = call.user_tag();
    let why = said(call.lang, "x2_ih_case_revoke_reason", &[("tag", &tag)]);
    let revoked = revoked::revoke(&call.engine.db, guild_id, sanction_id, &why).await;
    let is_revoked = revoked.unwrap_or_else(|error| {
        tracing::warn!(?error, guild_id, sanction_id, "sanction non révoquée");
        false
    });
    let asked = Asked {
        guild_id,
        user_id,
        section: Section::Sanctions,
        page: page_in(&parts, 1),
    };
    render(call, asked).await?;
    if !is_revoked {
        let failed = said(call.lang, "x2_ih_case_revoke_failed", &[]);
        call.follow_up_privately(&Message::text(failed)).await?;
    }
    Ok(())
}
