//! `/channel`: a channel emptied by making it again, copied, or shown in a card
//! (`apps/bot/src/commands/moderation/channel.ts`).
use runique::prelude::*;

use base_discord::{
    Refusal,
    requests::messages::{Embed, Message, post},
    rights::{permissions::MANAGE_CHANNELS, reach::BotReach},
    server_content::{
        channel_changes::{copy, copy_as, remove},
        server::{self, Channel},
    },
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};

use crate::{
    answers::{refuse, show, show_embed},
    cards,
};

const IMPOSSIBLE: &str = "x1_channel_impossible_title";
const BROKEN: &str = "x1_channel_error_title";
const NO_CARD: &str = "fi_error_title";
/// What an unforeseen failure is told as (`GENERIC_ERROR_MESSAGE` of `publicError.ts`).
const UNEXPECTED: &str = "Une erreur inattendue est survenue. Réessayez dans quelques instants.";

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let here = call.channel_ids.first();
    let path = call.path();
    let (Some(guild_id), Some(here)) = (call.guild_id.as_deref(), here) else {
        return if path == ["info"] {
            refuse(call, NO_CARD, "fi_guild_only").await
        } else {
            refuse(call, IMPOSSIBLE, "x1_channel_guild_only").await
        };
    };
    match path.as_slice() {
        ["clear"] => clear(call, guild_id, here).await,
        ["duplicate"] => {
            let chosen = call.channel("salon").map(|channel| channel.id.to_string());
            duplicate(call, guild_id, chosen.as_ref().unwrap_or(here)).await
        }
        _ => {
            let chosen = call
                .channel("channel")
                .map(|channel| channel.id.to_string());
            show_card(call, guild_id, chosen.as_ref().unwrap_or(here)).await
        }
    }
}

fn why(call: &CommandCall, text: &str, failure: &Failed) -> String {
    let error = failure.told_or(|| UNEXPECTED.to_string());
    said_with(call.lang, text, &[("error", &error)])
}

/// Makes the channel again with all its settings, then removes the full one.
async fn clear(call: &CommandCall, guild_id: &str, channel_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let (found, reach) = tokio::try_join!(server::server(guild_id), BotReach::on(guild_id))?;
    let server = (*found).as_ref();
    // Discord keeps the channel of the rules of a community.
    let is_of_rules = server
        .and_then(|server| server.protection.rules_channel_id.as_deref())
        .is_some_and(|rules| rules == channel_id);
    let is_removable = server
        .and_then(|server| server.channel(channel_id))
        .is_some_and(|channel| !channel.is_thread())
        && !is_of_rules
        && reach.has(MANAGE_CHANNELS);
    if !is_removable {
        return refuse(call, IMPOSSIBLE, "x1_channel_clear_unsupported").await;
    }
    let clearing = Message::text(said(call.lang, "x1_channel_clearing"));
    call.edit_answer(&clearing).await?;

    let who = call.user_tag();
    let by = [("user", who.as_str())];
    let reason = said_with(call.lang, "x1_channel_clear_reason", &by);
    let made_again = async {
        let new = copy(guild_id, channel_id, &reason).await?;
        if let Err(error) = remove(channel_id, &reason).await {
            // Else the server would keep both.
            if let Err(error) = remove(&new.id, &reason).await {
                tracing::warn!(%error, channel_id = new.id, "copie d'un salon non supprimée");
            }
            return Err(error);
        }
        Ok(new)
    };
    let new = match made_again.await {
        Ok(new) => new,
        Err(error) => {
            let failure = Failed::from(error);
            tracing::warn!(%failure, guild_id, channel_id, "salon non nettoyé");
            let why = why(call, "x1_channel_clear_error", &failure);
            return show(call, BROKEN, Err(why)).await;
        }
    };
    if !new.takes_messages() {
        return Ok(());
    }
    let title = said(call.lang, "x1_channel_cleaned_title");
    let body = said(call.lang, "x1_channel_cleaned_body");
    let embed = Embed {
        footer: Some(said_with(call.lang, "x1_channel_cleaned_footer", &by)),
        ..embeds::success(call.lang, &title, body).await
    };
    // The channel is clean already: what it couldn't be told changes nothing.
    if let Err(error) = post(&new.id, &Message::embed(embed)).await {
        tracing::warn!(%error, guild_id, "nettoyage d'un salon non annoncé");
    }
    Ok(())
}

async fn duplicate(call: &CommandCall, guild_id: &str, channel_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let found = server::server(guild_id).await?;
    let source = (*found)
        .as_ref()
        .and_then(|server| server.channel(channel_id))
        .filter(|channel| !channel.is_thread());
    let Some(source) = source else {
        return refuse(call, IMPOSSIBLE, "x1_channel_dup_unsupported").await;
    };
    let who = call.user_tag();
    let reason = said_with(call.lang, "x1_channel_dup_reason", &[("user", &who)]);
    match copied(call, guild_id, source, &reason).await {
        Ok(copy_id) => {
            let title = said(call.lang, "x1_channel_dup_title");
            let values = [
                ("source", &*format!("<#{channel_id}>")),
                ("copy", &format!("<#{copy_id}>")),
            ];
            let body = said_with(call.lang, "x1_channel_dup_body", &values);
            let embed = embeds::success(call.lang, &title, body).await;
            show_embed(call, Message::embed(embed)).await
        }
        Err(refusal) => {
            let failure = Failed::from(refusal);
            tracing::warn!(%failure, guild_id, channel_id, "salon non dupliqué");
            let why = why(call, "x1_channel_dup_error", &failure);
            show(call, BROKEN, Err(why)).await
        }
    }
}

async fn copied(
    call: &CommandCall,
    guild_id: &str,
    source: &Channel,
    reason: &str,
) -> Result<String, Refusal> {
    let usual = format!("{}-copy", source.name);
    let name = call.text("nom").filter(|name| !name.is_empty());
    let copy = copy_as(guild_id, &source.id, name.unwrap_or(&usual), reason).await?;
    Ok(copy.id)
}

async fn show_card(call: &CommandCall, guild_id: &str, channel_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let found = server::server(guild_id).await?;
    let channel = (*found)
        .as_ref()
        .and_then(|server| server.channel(channel_id));
    if let Some(thread) = channel.filter(|channel| channel.is_thread()) {
        let parent = thread.parent_id().map(|id| format!("<#{id}>"));
        let parent = parent.unwrap_or_else(|| "#?".to_string());
        let why = said_with(call.lang, "fi_channel_thread", &[("parent", &parent)]);
        return show(call, NO_CARD, Err(why)).await;
    }
    match cards::of_channel(call, guild_id, channel_id).await? {
        Some(card) => show_embed(call, Message::embed(card)).await,
        None => refuse(call, NO_CARD, "fi_channel_not_found").await,
    }
}
