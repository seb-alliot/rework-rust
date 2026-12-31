//! `/clear`: removes the last messages of a channel, or those of one member
//! (`apps/bot/src/commands/moderation/clear.ts`).
use runique::{chrono::TimeDelta, prelude::tracing};

use base_database::db::now;
use base_discord::requests::messages::{Message, Page, history, remove_many};
use base_writing::format::created_at_of_id;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};

/// Discord removes at once nothing older.
const REMOVED_WITHIN: TimeDelta = TimeDelta::days(14);
const MOST: u8 = 100;

pub async fn clear(call: &CommandCall) -> Result<(), Failed> {
    let channel_id = call.guild_id.as_ref().and(call.channel_ids.first());
    let Some(channel_id) = channel_id else {
        let title = said(call.lang, "b2_action_impossible");
        let why = said(call.lang, "b2_clear_text_channel_only");
        let embed = embeds::failure(call.lang, &title, why).await;
        return call.answer_privately(&Message::embed(embed)).await;
    };
    call.answer_later_privately().await?;

    let member_id = call
        .member("membre")
        .map(|member| member.user.id.to_string());
    let embed = match remove_last(call, channel_id, member_id.as_deref()).await {
        Ok(0) => {
            let title = said(call.lang, "b2_clear_none_title");
            embeds::failure(call.lang, &title, said(call.lang, "b2_clear_none_desc")).await
        }
        Ok(count) => {
            let count = count.to_string();
            let title = said(call.lang, "b2_clear_done_title");
            let details = match member_id {
                Some(id) => {
                    let values = [("count", count.as_str()), ("user", &format!("<@{id}>"))];
                    said_with(call.lang, "b2_clear_done_desc_user", &values)
                }
                None => said_with(call.lang, "b2_clear_done_desc", &[("count", &count)]),
            };
            embeds::success(call.lang, &title, details).await
        }
        Err(failure) => {
            tracing::warn!(%failure, channel_id, "messages non supprimés");
            let values = [("error", failure.told())];
            let why = said_with(call.lang, "b2_clear_error", &values);
            embeds::failure(call.lang, &said(call.lang, "b2_err_title"), why).await
        }
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// How many messages were removed.
async fn remove_last(
    call: &CommandCall,
    channel_id: &str,
    member_id: Option<&str>,
) -> Result<usize, Failed> {
    let asked = call.integer("nombre").unwrap_or(1).clamp(1, MOST.into());
    let asked = u8::try_from(asked).unwrap_or(MOST);
    // Read further when only one member's are wanted.
    let read = if member_id.is_some() {
        asked.saturating_mul(2).min(MOST)
    } else {
        asked
    };
    let posted = history(channel_id, read, Page::Latest).await?;
    let oldest = now() - REMOVED_WITHIN;
    let removed: Vec<&str> = posted
        .iter()
        .filter(|message| member_id.is_none_or(|id| message.author.id == id))
        .take(asked.into())
        .map(|message| message.id.as_str())
        .filter(|id| created_at_of_id(id).is_some_and(|at| at > oldest))
        .collect();
    if !removed.is_empty() {
        remove_many(channel_id, &removed).await?;
    }
    Ok(removed.len())
}
