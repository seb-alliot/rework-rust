//! The settings a member keeps for their channels, laid on one.
pub mod admitted;

use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    members::nickname_and_voice::disconnect,
    requests::changes::Target,
    rights::permissions::VIEW_CHANNEL,
    server_content::{
        channel_changes::{ChannelSettings, edit},
        channels::rename,
    },
};
use discord_shared::{
    sending::brief_wait::{Waited, briefly},
    voices::voice,
};
use guild_temp_voice::{
    acting::MemberAction,
    open::{self, TempChannel},
    own_settings::OwnSettings,
    rights::BANNED,
};

use crate::{
    around::{Around, now_in_ms},
    channel::{
        OnDiscord, locking,
        trusting::{let_in, offered_to_member},
        visibility,
    },
    writing::{change_mode, roles::reserved_role},
};
use admitted::{Admitted, admitted};

const NO_REASON: &str = "";

/// Lays the settings on the channel, within its turn: first what protects it, then its
/// name and its seats. What is refused is logged and stops nothing else. A reserved channel
/// keeps its lock and its visibility, which hold the reservation: gives whether it is one.
///
/// Who writes and what is saved of the channel are the caller's. `banned` spares asking
/// again for those the creation already looked at.
pub async fn lay(
    around: &Around,
    channel: &mut OnDiscord,
    settings: &OwnSettings,
    banned: Option<Vec<Admitted>>,
) -> bool {
    let channel_id = channel.id.clone();
    let Some(open) = open::read(&channel_id) else {
        return false;
    };
    let is_reserved =
        open.is_reserved_for_members || reserved_role(around, &channel_id).await.is_some();
    let owner_id = open.owner_id.as_str();

    let banned = match banned {
        Some(banned) => banned,
        None => admitted(around, owner_id, &settings.banned, MemberAction::Ban).await,
    };
    for member in &banned {
        ban(around, channel, &member.id).await;
    }
    if !is_reserved && settings.is_locked != channel.rules.is_locked() {
        let changed = if settings.is_locked {
            locking::lock(around, channel, &open, None).await
        } else {
            locking::unlock(around, channel, &open).await
        };
        log_if_refused(changed, &channel_id, "verrou");
    }
    let mut to_trust = settings.trusted.clone();
    to_trust.retain(|id| !settings.banned.contains(id));
    let to_trust = admitted(around, owner_id, &to_trust, MemberAction::Trust).await;
    for member in &to_trust {
        trust(around, channel, &open, member).await;
    }
    if !is_reserved {
        let seen = open::change(&channel_id, |open| {
            open.visibility = Some(settings.visibility);
            open.clone()
        });
        if let Some(open) = seen {
            let changed = visibility::apply(around, channel, &open, None).await;
            log_if_refused(changed, &channel_id, "visibilité");
        }
    }
    if let Some(name) = &settings.name
        && *name != channel.name
        && rename_soon(&channel_id, name).await
    {
        channel.name.clone_from(name);
    }
    if settings.seats != channel.seats {
        let seats = ChannelSettings {
            user_limit: Some(settings.seats),
            ..ChannelSettings::default()
        };
        let changed = edit(&channel_id, &seats, NO_REASON).await;
        if changed.is_ok() {
            channel.seats = settings.seats;
        }
        log_if_refused(changed, &channel_id, "limite");
    }
    is_reserved
}

/// [`lay`], with who writes, on a channel already open; and saves what its panel shows.
pub async fn lay_with_writing(
    around: &Around,
    channel: &mut OnDiscord,
    settings: &OwnSettings,
) -> bool {
    let is_reserved = lay(around, channel, settings, None).await;
    let channel_id = channel.id.clone();
    let mode = settings.write_mode;
    if mode.is_some() {
        let present = voice::present_in(&around.guild_id, &channel_id);
        if let Err(error) = change_mode(around, channel, mode, &present).await {
            tracing::warn!(%error, channel_id, "mode d'écriture enregistré non appliqué");
        }
    }
    if let Err(error) = open::save_panel_state(around.db(), &channel_id).await {
        tracing::warn!(%error, channel_id, "état du salon vocal non enregistré");
    }
    is_reserved
}

fn log_if_refused(done: Result<(), DiscordError>, channel_id: &str, setting: &str) {
    if let Err(error) = done {
        tracing::warn!(%error, channel_id, setting, "réglage vocal enregistré non appliqué");
    }
}

/// By identifier: someone who left the server is kept out if they come back.
async fn ban(around: &Around, channel: &mut OnDiscord, member_id: &str) {
    if channel.rules.of(member_id).1 & VIEW_CHANNEL == 0
        && !channel
            .try_to_write(Target::Member(member_id), BANNED)
            .await
    {
        return;
    }
    open::change(&channel.id, |open| open.origins.forget(member_id));
    let guild_id = around.guild_id.as_str();
    if voice::place_of(guild_id, member_id).as_deref() == Some(channel.id.as_str())
        && let Err(error) = disconnect(guild_id, member_id, NO_REASON).await
    {
        let channel_id = &channel.id;
        tracing::warn!(%error, channel_id, member_id, "membre bloqué non sorti du salon vocal");
    }
}

/// What the category lets them have, and no more.
async fn trust(around: &Around, channel: &mut OnDiscord, open: &TempChannel, member: &Admitted) {
    let Some(known) = member.on_server() else {
        return;
    };
    let Some(offered) = offered_to_member(around, channel, known) else {
        return;
    };
    if let Err(error) = let_in(channel, open, &member.id, offered).await {
        let (channel_id, member_id) = (&channel.id, &member.id);
        tracing::warn!(%error, channel_id, member_id, "membre enregistré non autorisé");
    }
}

/// Renames the channel, or lets Discord do it when it takes too long, without keeping the
/// turn of the channel; whether it is done or on its way.
async fn rename_soon(channel_id: &str, name: &str) -> bool {
    let (channel, name) = (channel_id.to_string(), name.to_string());
    let renamed = briefly(async move {
        let renamed = rename(&channel, &name, NO_REASON).await;
        renamed.inspect_err(|error| {
            tracing::warn!(%error, channel_id = channel, setting = "nom", "réglage vocal enregistré non appliqué");
        })
    });
    let is_taken = !matches!(renamed.await, Waited::Refused(_));
    // It counts among those Discord allows: the button says how many are left.
    if is_taken {
        open::change(channel_id, |open| open.renames.note(now_in_ms()));
    }
    is_taken
}
