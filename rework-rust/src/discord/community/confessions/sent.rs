//! The forms sent.
use super::{
    FORM, REPLY_FORM, REPORT_FORM, REVEAL_FORM,
    forms::{CONTENT, NOTIFY, REASON, REPLIES, REPLIES_CLOSED, SENSITIVE, STAFF_READS},
    is_admin, is_filtered, place_of, target_in,
    texts::{not_sent, revealed, tell, tell_later},
};
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said_with, sending::calls::FormCall};
use guild_confessions::posts::{self, Draft, Reported};

pub async fn confession(call: &FormCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(reader)) = (&call.guild_id, call.custom_id.strip_prefix(FORM)) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let text = call.text(CONTENT).unwrap_or_default();
    let is_closed = call
        .chosen(REPLIES)
        .is_some_and(|chosen| chosen.iter().any(|value| value == REPLIES_CLOSED));
    let draft = Draft {
        text,
        takes_replies: !is_closed,
        is_sensitive: call.is_checked(SENSITIVE),
        tells_replies: call.is_checked(NOTIFY),
        knows_staff_reads: reader == STAFF_READS,
    };
    let is_filtered = is_filtered(call, guild_id).await?;
    let place = place_of(call, guild_id);
    let answer = match posts::send(place, &call.user_id, &draft, is_filtered).await? {
        Ok(sent) => {
            let name = if sent.is_pending {
                "conf_sent_pending"
            } else {
                "conf_sent"
            };
            let number = sent.number.to_string();
            Message::text(said_with(call.lang, name, &[("number", &number)]))
        }
        Err(why) => not_sent(call.lang, why, text),
    };
    call.edit_answer(&answer).await
}

pub async fn reply(call: &FormCall) -> Result<(), Failed> {
    let about = call.custom_id.strip_prefix(REPLY_FORM);
    let about = about.and_then(|about| about.split_once(':'));
    let (Some(guild_id), Some((confession_id, reader))) = (&call.guild_id, about) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let text = call.text(CONTENT).unwrap_or_default();
    let is_filtered = is_filtered(call, guild_id).await?;
    let sent = posts::reply(
        place_of(call, guild_id),
        &call.user_id,
        confession_id,
        text,
        reader == STAFF_READS,
        is_filtered,
    );
    let answer = match sent.await? {
        Ok(mask) => Message::text(said_with(call.lang, "conf_reply_sent", &[("mask", &mask)])),
        Err(why) => not_sent(call.lang, why, text),
    };
    call.edit_answer(&answer).await
}

pub async fn reveal(call: &FormCall) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, REVEAL_FORM);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    // They may have lost the permission since the form was opened.
    if !is_admin(call) {
        return tell(call, "conf_err_admin_only").await;
    }
    call.answer_later_privately().await?;
    let reason = call.text(REASON).map(str::trim);
    let reason = reason.filter(|reason| !reason.is_empty());
    let place = place_of(call, guild_id);
    match posts::reveal(place, &target, &call.user_id, reason).await? {
        Some(author) => {
            let told = revealed(call.lang, &author);
            call.edit_answer(&Message::text(told)).await
        }
        None => tell_later(call, "conf_err_not_found").await,
    }
}

pub async fn report(call: &FormCall) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, REPORT_FORM);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let reason = call.text(REASON).map(str::trim).unwrap_or_default();
    // Discord takes spaces alone for an answer: the staff would be told of nothing.
    if reason.is_empty() {
        return tell_later(call, "conf_err_empty").await;
    }
    let place = place_of(call, guild_id);
    let told = match posts::report(place, &target, &call.user_id, reason).await? {
        Reported::Done => "conf_report_sent",
        Reported::Already => "conf_report_already",
        Reported::NotFound => "conf_err_not_found",
        Reported::Unavailable => "conf_report_unavailable",
    };
    tell_later(call, told).await
}
