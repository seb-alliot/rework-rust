//! Nobody was chosen: the channel is there to be claimed.
use runique::prelude::tracing;

use base_discord::requests::messages::{Message, post as post_message};
use guild_temp_voice::{
    open,
    ownership::ClaimedBy,
    presentation::{Components, Presentation},
    settings::ModuleSettings,
};

use super::{
    claim_message::{ClaimMessage, Offer},
    is_there,
    notes::{note, own, reason},
    stages::{self, Stage},
};
use crate::{
    around::Around,
    panel::{icons::Icons, refresh},
    sent_message::SentMessage,
    turns,
};

/// Whether `former_id` still owns the channel without being there.
fn is_without_owner(around: &Around, channel_id: &str, former_id: &str) -> bool {
    let is_theirs = open::read(channel_id).is_some_and(|open| open.owner_id == former_id);
    is_theirs && !is_there(&around.guild_id, channel_id, former_id)
}

/// Posts the message to claim the channel, when the server wants one: the button of the
/// panel does it anyway. `why` goes to the journal. Never within the turn of the channel.
pub async fn post(around: &Around, channel_id: &str, former_id: &str, why: String) {
    let (guild_id, lang) = (around.guild_id.as_str(), around.lang);
    refresh::soon(&around.engine, guild_id, channel_id);
    if !is_without_owner(around, channel_id, former_id) {
        return;
    }
    let settings = ModuleSettings::read(around.db(), guild_id).await;
    let lines = vec![reason(lang, why)];
    if !settings.ownership.offers_claim {
        return note(around, channel_id, own(lang, "claim_open"), lines).await;
    }

    let offer = Offer {
        channel_id: channel_id.to_string(),
        former_id: former_id.to_string(),
        is_for_staff: settings.ownership.claimed_by == ClaimedBy::Staff,
        lang,
    };
    let (embed, buttons) = offer.drawn(&Icons::read().await);
    let opened_by = open::read(channel_id).and_then(|open| open.generator_id);
    let looks = Presentation::in_channel(&settings, &around.generators, opened_by.as_deref());
    let keeps_embeds = looks.components == Components::Embed;
    let message = Message {
        embeds: vec![embed],
        components: Some(vec![buttons]),
        keeps_embeds,
        ..Message::default()
    };
    let message_id = match post_message(channel_id, &message).await {
        Ok(id) => id,
        Err(error) => {
            tracing::warn!(%error, channel_id, "message de récupération du salon vocal non posté");
            return note(around, channel_id, own(lang, "claim_post_failed"), lines).await;
        }
    };
    let message = ClaimMessage {
        offer,
        sent: SentMessage {
            channel_id: channel_id.to_string(),
            message_id,
            keeps_embeds,
        },
    };
    if is_waiting_now(around, &message).await {
        note(around, channel_id, own(lang, "claim_posted"), lines).await;
    } else {
        message.sent.remove().await;
    }
}

/// `false` when the owner came back, or the channel went to someone, while it was posted.
async fn is_waiting_now(around: &Around, message: &ClaimMessage) -> bool {
    let Offer {
        channel_id,
        former_id,
        ..
    } = &message.offer;
    let _turn = turns::wait_for_channel(channel_id).await;
    is_without_owner(around, channel_id, former_id)
        && stages::read(channel_id).is_none()
        && stages::start(channel_id, Stage::Waiting(message.clone())).is_some()
}
