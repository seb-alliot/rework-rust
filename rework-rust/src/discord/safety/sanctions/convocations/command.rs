//! `/convoquer`: summons a member.
// Bot: convoquer.ts, and convocationService.ts for `createConvocation`.
use runique::{chrono::TimeDelta, prelude::*};

use super::{ACKNOWLEDGED, shown, signs};
use crate::stopped::Stopped;
use base_database::db::now;
use base_discord::{
    requests::messages::{Message, post_or_why, react},
    server_content::{
        channels,
        server::kind,
        threads::{self, NewThread},
    },
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{ChosenMember, CommandCall},
};
use entities_team::convocation::{ActiveModel, Entity, Model};
use guild_core::network::data_server;
use guild_moderation::bot_texts::said;

const USUAL_HOURS: i64 = 48;
const A_WEEK: u32 = 7 * 24 * 60;
const LONGEST_THREAD_NAME: usize = 100;
const UNEXPECTED: &str = "Une erreur inattendue est survenue. Réessayez dans quelques instants.";

pub async fn summon(call: &CommandCall) -> Result<(), Failed> {
    let lang = call.lang;
    let (Some(guild_id), Some(target)) = (call.guild_id.as_deref(), call.member("membre")) else {
        return Ok(());
    };
    let target_id = target.user.id.to_string();
    if target.user.bot || target_id == call.user_id {
        let refusal = said(lang, "x1_convoquer_bad_target", &[]);
        return call.answer_privately(&Message::text(refusal)).await;
    }
    call.answer_later_privately().await?;
    let told = match create(call, guild_id, &target).await {
        Ok(Some(thread_id)) => {
            let values = [
                ("userId", target_id.as_str()),
                ("threadId", thread_id.as_str()),
            ];
            said(lang, "x1_convoquer_sent", &values)
        }
        Ok(None) => said(lang, "x1_convoquer_bad_channel", &[]),
        Err(stopped) => said(lang, "x1_convoquer_fail", &[("error", &why(stopped))]),
    };
    call.edit_answer(&Message::text(told)).await
}

fn why(stopped: Stopped) -> String {
    match stopped {
        Stopped::Refused { why, .. } | Stopped::Told(why) => why,
        Stopped::Broken(failure) => {
            tracing::error!(%failure, "convocation impossible");
            match failure.told() {
                told if told == Failed::Undelivered("").told() => UNEXPECTED.to_string(),
                told => told.to_string(),
            }
        }
    }
}

/// Gives the thread; `None` in a channel that can't have one under a message.
async fn create(
    call: &CommandCall,
    guild_id: &str,
    target: &ChosenMember<'_>,
) -> Result<Option<String>, Stopped> {
    let Some(channel_id) = call.channel_ids.first() else {
        return Ok(None);
    };
    let channel = channels::read(channel_id).await?;
    if !channel.is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)) {
        return Ok(None);
    }
    let db = &call.engine.db;
    let hours = call.integer("delai").unwrap_or(USUAL_HOURS);
    let waiting = call.channel("salon_attente");
    let summoned = ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        user_id: Set(target.user.id.to_string()),
        staff_id: Set(call.user_id.clone()),
        reason: Set(call.text("raison").unwrap_or_default().trim().to_string()),
        deadline: Set(now() + TimeDelta::hours(hours)),
        expiry_action: Set(call.text("expiration").unwrap_or("ALERT").to_string()),
        waiting_channel_id: Set(waiting.map(|channel| channel.id.to_string())),
        channel_id: Set(channel_id.clone()),
        ..<ActiveModel as Default>::default()
    }
    .insert(db)
    .await?;

    match open(call, guild_id, target, &summoned).await {
        Ok(thread_id) => {
            signs::wait_for_answer(db, &thread_id, &summoned.user_id).await;
            Ok(Some(thread_id))
        }
        Err(stopped) => {
            // The member never saw it: no deadline runs against them.
            if let Err(error) = Entity::delete_by_id(summoned.id.as_str()).exec(db).await {
                tracing::error!(%error, convocation = summoned.id, "convocation non retirée");
            }
            Err(stopped)
        }
    }
}

/// Posts the message, opens its thread, and keeps where both are.
async fn open(
    call: &CommandCall,
    guild_id: &str,
    target: &ChosenMember<'_>,
    summoned: &Model,
) -> Result<String, Stopped> {
    let (channel_id, user_id, lang) = (&summoned.channel_id, &summoned.user_id, call.lang);
    let message = shown::message(summoned, lang).await;
    let message_id = post_or_why(channel_id, &message).await;
    let message_id = message_id.map_err(Failed::from)?;
    if let Err(error) = react(channel_id, &message_id, ACKNOWLEDGED).await {
        tracing::warn!(%error, channel_id, "réaction d'une convocation non posée");
    }
    let name = format!("{} {}", signs::THREAD_NAME, target.user.name);
    let thread = NewThread {
        name: cut_text(&name, LONGEST_THREAD_NAME),
        minutes_before_archive: Some(A_WEEK),
        ..NewThread::default()
    };
    let thread_id = threads::open_on(channel_id, &message_id, &thread, "").await?;
    if let Err(error) = threads::add_member(&thread_id, user_id).await {
        tracing::warn!(%error, thread_id, "membre convoqué non ajouté au fil");
    }
    let intro = shown::thread_intro(summoned, guild_id, lang);
    let posted = post_or_why(&thread_id, &intro).await;
    posted.map_err(Failed::from)?;

    ActiveModel {
        id: Set(summoned.id.clone()),
        message_id: Set(Some(message_id)),
        thread_id: Set(Some(thread_id.clone())),
        ..<ActiveModel as Default>::default()
    }
    .update(&call.engine.db)
    .await?;
    Ok(thread_id)
}
