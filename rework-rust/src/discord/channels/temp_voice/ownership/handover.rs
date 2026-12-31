//! The owner leaves while others are still there: they are asked in private who comes next,
//! and the channel is there to be claimed when they don't answer.
use runique::prelude::{AEngine, Duration, tokio};
use tokio::sync::oneshot::Receiver;

use discord_shared::language::said;
use guild_temp_voice::{
    open,
    ownership::Ownership,
    presentation::{Components, Presentation},
    settings::ModuleSettings,
};

use super::{
    around_of, claim_offer,
    handover_card::{self, HandoverCard},
    is_there,
    notes::{note, own, own_with, reason},
    stages::{self, Stage},
};
use crate::{
    around::{Around, now_in_ms},
    panel::people::people_in,
    turns,
};

/// What became of the channel while the message was sent.
enum Sent {
    /// It waits for its answer.
    Waits(Receiver<()>),
    Undelivered,
    ChannelGone,
    OwnerBack,
    TakenBy(String),
}

fn end_of(wait: u32) -> i64 {
    now_in_ms() + i64::from(wait) * 1000
}

/// To call once `owner_id` left the voice channel. Never within its turn.
pub async fn offer(engine: &AEngine, guild_id: &str, channel_id: &str, owner_id: &str) {
    let Some(number) = begin(guild_id, channel_id, owner_id).await else {
        return;
    };
    let Some(around) = around_of(engine, guild_id).await else {
        // Nothing would end it, and nobody could claim the channel.
        stages::end_if(channel_id, number);
        return;
    };
    let settings = ModuleSettings::read(around.db(), guild_id).await;
    let present = people_in(guild_id, channel_id).await;
    let (lang, wait) = (around.lang, settings.ownership.wait);
    let why_not = if present.is_empty() {
        Some("motif_empty")
    } else {
        (!settings.ownership.asks_owner).then_some("motif_dm_off")
    };
    if let Some(why) = why_not {
        if stages::end_if(channel_id, number).is_some() {
            claim_offer::post(&around, channel_id, owner_id, own(lang, why)).await;
        }
        return;
    }

    // They came back, or the channel went to someone else, while all this was read.
    if !waits_until(channel_id, number, end_of(wait)) {
        return;
    }
    let opened_by = open::read(channel_id).and_then(|open| open.generator_id);
    let looks = Presentation::in_channel(&settings, &around.generators, opened_by.as_deref());
    let keeps_embeds = looks.components == Components::Embed;
    let card =
        handover_card::send(&around, channel_id, owner_id, &present, wait, keeps_embeds).await;
    let sent = once_sent(&around, channel_id, owner_id, number, card.clone(), wait).await;
    let over = match sent {
        Sent::Waits(stopped) => {
            let delay = Duration::from_secs(u64::from(wait));
            let (engine, guild_id) = (engine.clone(), guild_id.to_string());
            let (channel, owner_id) = (channel_id.to_string(), owner_id.to_string());
            stages::when_over(delay, stopped, async move {
                time_is_up(&engine, &guild_id, &channel, &owner_id, number).await;
            });
            return note_sent(&around, channel_id, wait).await;
        }
        Sent::Undelivered => {
            let why = own(lang, "motif_dm_closed");
            return claim_offer::post(&around, channel_id, owner_id, why).await;
        }
        Sent::TakenBy(next_id) => {
            if let Some(card) = &card {
                card.tell_taken_by(&next_id).await;
            }
            return;
        }
        Sent::ChannelGone => "handover_channel_deleted",
        Sent::OwnerBack => "handover_owner_back",
    };
    if let Some(card) = &card {
        card.tell_over(over).await;
    }
}

/// The stage begins before anything is read: whoever wants to claim the channel meanwhile
/// is told to wait. `None` when they came back already, or own it no more.
async fn begin(guild_id: &str, channel_id: &str, owner_id: &str) -> Option<u64> {
    let (number, former) = {
        let _turn = turns::wait_for_channel(channel_id).await;
        let open = open::read(channel_id)?;
        if open.owner_id != owner_id || is_there(guild_id, channel_id, owner_id) {
            return None;
        }
        let stage = Stage::Handover {
            owner_id: owner_id.to_string(),
            ends_at: end_of(Ownership::default().wait),
            card: None,
        };
        stages::start(channel_id, stage)?
    };
    // That of who had claimed it: the channel is theirs, and no longer to be undone.
    if let Some(former) = former {
        former.tell_taken_by(owner_id).await;
    }
    Some(number)
}

/// `false` when the stage is over.
fn waits_until(channel_id: &str, number: u64, moment: i64) -> bool {
    stages::change(channel_id, number, |stage| {
        if let Stage::Handover { ends_at, .. } = stage {
            *ends_at = moment;
        }
    })
}

/// `card` is `None` when it didn't reach them.
async fn once_sent(
    around: &Around,
    channel_id: &str,
    owner_id: &str,
    number: u64,
    sent: Option<HandoverCard>,
    wait: u32,
) -> Sent {
    let _turn = turns::wait_for_channel(channel_id).await;
    let owner_now = open::read(channel_id).map(|open| open.owner_id);
    let is_back = is_there(&around.guild_id, channel_id, owner_id);
    let was_sent = sent.is_some();
    if owner_now.as_deref() == Some(owner_id) && !is_back && was_sent {
        stages::change(channel_id, number, |stage| {
            if let Stage::Handover { card, ends_at, .. } = stage {
                *card = sent;
                *ends_at = end_of(wait);
            }
        });
        if let Some(stopped) = stages::arm(channel_id, number) {
            return Sent::Waits(stopped);
        }
    }
    let was_waiting = stages::end_if(channel_id, number).is_some();
    match owner_now {
        None => Sent::ChannelGone,
        Some(next_id) if next_id != owner_id => Sent::TakenBy(next_id),
        // Came back and left again: another message took over.
        Some(_) if is_back || !was_waiting => Sent::OwnerBack,
        Some(_) => Sent::Undelivered,
    }
}

async fn note_sent(around: &Around, channel_id: &str, wait: u32) {
    let lang = around.lang;
    let seconds = wait.to_string();
    let via = said(lang, "log_tempvoice_field_via");
    let delay = own_with(lang, "delay", &[("seconds", &seconds)]);
    let lines = vec![(via, own(lang, "dm"), true), reason(lang, delay)];
    note(around, channel_id, own(lang, "handover_sent"), lines).await;
}

async fn time_is_up(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    owner_id: &str,
    number: u64,
) {
    let stage = {
        let _turn = turns::wait_for_channel(channel_id).await;
        // They have just come back, which ends the stage.
        if is_there(guild_id, channel_id, owner_id) {
            return;
        }
        stages::end_if(channel_id, number)
    };
    let Some(Stage::Handover { card, .. }) = stage else {
        return;
    };
    if let Some(card) = card {
        card.tell_over("handover_expired").await;
    }
    if let Some(around) = around_of(engine, guild_id).await {
        let label = own(around.lang, "handover_timeout");
        note(&around, channel_id, label, Vec::new()).await;
        let why = own(around.lang, "motif_timeout");
        claim_offer::post(&around, channel_id, owner_id, why).await;
    }
}
