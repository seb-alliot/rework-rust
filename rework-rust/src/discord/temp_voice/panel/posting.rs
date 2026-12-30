//! The message of the panel: posted once with the channel, then only written over. It is
//! never posted again, which fails precisely when the chat is closed.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{AEngine, HashSet, LazyLock, serde_json::Value, tracing};

use base_discord::{
    DiscordError,
    requests::messages::{self, Mentions, Message, Page, Posted},
};
use guild_temp_voice::{
    open,
    presentation::{Components, Presentation},
    settings::{ModuleSettings, OwnerMention},
};

use super::{PREFIX, Panel, Written};
use crate::{around::Around, channel::OnDiscord};

/// How far back the panel is looked for.
const LATEST: u8 = 25;

/// The other messages of the bot in the chat of a channel: the one to claim it, and those
/// of the requests to enter.
const OTHER_MESSAGES: [&str; 3] = ["reclamer", "reclam_annuler", "demande_"];

/// The channels whose panel is made of containers while the server asks for embeds:
/// Discord never takes that back from a message.
static STAY_CONTAINERS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

fn stay_containers() -> MutexGuard<'static, HashSet<String>> {
    let channels = STAY_CONTAINERS.lock();
    channels.unwrap_or_else(PoisonError::into_inner)
}

/// Whether the panel couldn't become an embed as asked, which the settings then say.
pub fn stays_containers(channel_id: &str) -> bool {
    stay_containers().contains(channel_id)
}

pub fn forget(channel_id: &str) {
    stay_containers().remove(channel_id);
}

/// Posts the panel of a channel that was just opened. What is refused is logged and stops
/// nothing. Not within the turn of the channel: the picture may take time.
pub async fn post(around: &Around, channel: &OnDiscord) {
    let channel_id = channel.id.as_str();
    let Some(open) = open::read(channel_id) else {
        return;
    };
    let settings = ModuleSettings::read(around.db(), &around.guild_id).await;
    let panel = Panel::of(around, &settings, channel, &open).await;
    if panel.mention == OwnerMention::Apart {
        let owner_id = &open.owner_id;
        let mention = Message::text(format!("<@{owner_id}>"));
        let mention = mention.notifying(Mentions::of_member(owner_id));
        if let Err(error) = messages::post(channel_id, &mention).await {
            tracing::warn!(%error, channel_id, "mention du propriétaire non postée");
        }
    }
    let keeps_embeds = panel.components == Components::Embed;
    let message = panel.into_message(Written::New, keeps_embeds);
    match messages::post(channel_id, &message).await {
        Ok(id) => {
            open::change(channel_id, |open| open.panel_id = Some(id));
        }
        Err(error) => tracing::warn!(%error, channel_id, "panneau du salon vocal non posté"),
    }
}

/// Writes the panel as the channel is now; nothing for a channel or a panel that is gone.
pub(super) async fn rewrite(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
) -> Result<(), DiscordError> {
    if !open::is_open(channel_id) {
        return Ok(());
    }
    let Some(around) = Around::read(engine, guild_id).await? else {
        return Ok(());
    };
    // Removed by hand, the message remembered is no longer there: another one may be.
    if !is_rewritten(&around, channel_id).await? {
        open::change(channel_id, |open| open.panel_id = None);
        is_rewritten(&around, channel_id).await?;
    }
    Ok(())
}

/// `false` when the message is gone.
async fn is_rewritten(around: &Around, channel_id: &str) -> Result<bool, DiscordError> {
    let Some(open) = open::read(channel_id) else {
        return Ok(true);
    };
    let settings = ModuleSettings::read(around.db(), &around.guild_id).await;
    let generator_id = open.generator_id.as_deref();
    let looks = Presentation::in_channel(&settings, &around.generators, generator_id);
    let wants_embeds = looks.components == Components::Embed;
    let (message_id, is_containers) = match open.panel_id {
        // Only an embed depends on what the message is: this one needs no reading.
        Some(id) if !wants_embeds => (id, true),
        known => match find(around, channel_id, known.as_deref()).await? {
            Some(posted) => {
                let is_containers = posted.is_containers();
                (posted.id, is_containers)
            }
            None => return Ok(true),
        },
    };
    let channel = OnDiscord::read_alone(&around.guild_id, channel_id).await?;
    // Read again: Discord took its time.
    let Some(open) = open::read(channel_id) else {
        return Ok(true);
    };
    let panel = Panel::of(around, &settings, &channel, &open).await;
    let keeps_embeds = wants_embeds && !is_containers;
    note_what_it_stays(channel_id, wants_embeds && is_containers);
    let message = panel.into_message(Written::Over, keeps_embeds);
    match messages::edit(channel_id, &message_id, &message).await {
        Ok(()) => Ok(true),
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Logged once by channel.
fn note_what_it_stays(channel_id: &str, stays: bool) {
    if !stays {
        forget(channel_id);
        return;
    }
    if stay_containers().insert(channel_id.to_string()) {
        tracing::warn!(
            channel_id,
            "panneau déjà en Components V2 : le réglage V1 ne vaudra qu’au prochain salon"
        );
    }
    // Closed meanwhile, nothing would forget it.
    if !open::is_open(channel_id) {
        forget(channel_id);
    }
}

/// The message remembered, else the last one of the bot that is a panel: a restart
/// forgets which.
async fn find(
    around: &Around,
    channel_id: &str,
    known: Option<&str>,
) -> Result<Option<Posted>, DiscordError> {
    if let Some(id) = known
        && let Some(posted) = messages::read(channel_id, id).await?
    {
        return Ok(Some(posted));
    }
    let latest = messages::history(channel_id, LATEST, Page::Latest).await?;
    let mut own = latest
        .into_iter()
        .filter(|posted| posted.author.id == around.bot_id);
    let found = own.find(is_panel);
    let id = found.as_ref().map(|posted| posted.id.clone());
    open::change(channel_id, |open| open.panel_id = id);
    Ok(found)
}

fn is_panel(posted: &Posted) -> bool {
    let rows = posted.components.iter();
    let parts = rows.filter_map(|row| row.get("components")?.as_array());
    let names = parts.flatten().filter_map(|part| {
        let name = part.get("custom_id").and_then(Value::as_str)?;
        name.strip_prefix(PREFIX)
    });
    let names: Vec<&str> = names.collect();
    let is_other = |name: &&str| OTHER_MESSAGES.iter().any(|other| name.starts_with(other));
    !names.is_empty() && !names.iter().any(is_other)
}
