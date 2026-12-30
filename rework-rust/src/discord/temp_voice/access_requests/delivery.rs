//! Telling the owner of a request, one place after the other until one takes it: private
//! messages may be closed, and a channel chosen on the dashboard gone since.
use runique::prelude::tracing;

use base_discord::{
    requests::messages::{Mentions, post, tell},
    server_content::{channels::to_write_in, server},
};
use guild_temp_voice::requests::{RequestSettings, ToldIn};

use super::card::RequestCard;
use crate::around::Around;

/// Gives whether it is delivered.
pub async fn deliver(
    around: &Around,
    settings: &RequestSettings,
    channel_id: &str,
    owner_id: &str,
    card: &RequestCard,
) -> bool {
    for place in settings.told_in_order() {
        let is_told = match place {
            ToldIn::Voice => is_posted(channel_id, owner_id, card).await,
            ToldIn::Private => is_told_in_private(around, owner_id, card).await,
            ToldIn::Channel => match &settings.channel_id {
                Some(chosen) => {
                    takes_messages(around, chosen).await && is_posted(chosen, owner_id, card).await
                }
                None => false,
            },
        };
        if is_told {
            return true;
        }
    }
    false
}

/// With their name above it, which alone notifies them.
async fn is_posted(channel_id: &str, owner_id: &str, card: &RequestCard) -> bool {
    let mut message = card.message();
    message.content = Some(format!("<@{owner_id}>"));
    let message = message.notifying(Mentions::of_member(owner_id));
    let posted = post(channel_id, &message).await;
    if let Err(error) = &posted {
        tracing::warn!(%error, channel_id, "demande d'accès au salon vocal non postée");
    }
    posted.is_ok()
}

async fn takes_messages(around: &Around, channel_id: &str) -> bool {
    match to_write_in(&around.guild_id, channel_id).await {
        Ok(channel) => channel.is_some(),
        Err(error) => {
            tracing::warn!(%error, channel_id, "salon des demandes d'accès illisible");
            false
        }
    }
}

/// Only someone still on the server.
async fn is_told_in_private(around: &Around, owner_id: &str, card: &RequestCard) -> bool {
    match server::ask_member(&around.guild_id, owner_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return false,
        Err(error) => {
            tracing::warn!(%error, owner_id, "propriétaire du salon vocal illisible");
            return false;
        }
    }
    let told = tell(owner_id, card.message(), &around.sent_from()).await;
    if let Err(refusal) = &told {
        let why = refusal.in_full();
        tracing::debug!(owner_id, why, "demande d'accès non remise en privé");
    }
    told.is_ok()
}
