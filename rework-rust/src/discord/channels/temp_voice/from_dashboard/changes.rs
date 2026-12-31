//! Closing a channel, renaming it, reserving it for a role, for someone who may not be on
//! Discord at that time.
use std::collections::HashSet;

use base_discord::DiscordError;
use discord_shared::{module::Request, sending::brief_wait::Waited};
use guild_temp_voice::{open, rights::may_be_reserved_for};

use super::{
    Asked,
    outcome::{
        CHANGED, CLOSED, Done, FORMER_ROLE_STAYS, NOT_CLOSED, NOT_RENAMED, RENAMED_LATER,
        ROLE_REFUSED, Stopped, UNKNOWN_ROLE,
    },
};
use crate::{
    actions::{
        channel_settings::{count_new_name, send_new_name},
        reservation::role_change::RoleChange,
    },
    channel::OnDiscord,
    life::closing,
    turns,
};

pub async fn close(request: &Request) -> Result<Done, Stopped> {
    let asked = Asked::read(request).await?;
    let (around, id) = (&asked.around, asked.channel_id);
    let name = {
        let _turn = turns::wait_for_channel(id).await;
        asked.open()?;
        let name = match OnDiscord::read_alone(&around.guild_id, id).await {
            Ok(channel) => channel.name,
            // Gone without the bot being told: what is left of it goes too.
            Err(DiscordError::Refused(404)) => id.to_string(),
            Err(error) => return Err(error.into()),
        };
        let why = format!("Fermé depuis le dashboard par {}", asked.user);
        if !closing::close(around, id, why).await {
            return Err(NOT_CLOSED.into());
        }
        name
    };
    let action = format!("Fermeture forcée du salon temporaire {name}");
    let details = format!("Salon temporaire {name} ({id}) supprimé par l'administrateur.");
    asked.note(action, details).await;
    Ok(CLOSED)
}

pub async fn rename(request: &Request) -> Result<Done, Stopped> {
    let asked = Asked::read(request).await?;
    let name = request.body["name"].as_str().unwrap_or_default().trim();
    let former = {
        let _turn = turns::wait_for_channel(asked.channel_id).await;
        asked.open()?;
        if name.is_empty() {
            return Ok(CHANGED);
        }
        let former = asked.name().await?;
        count_new_name(asked.around.db(), asked.channel_id).await;
        former
    };
    let why = format!("Renommé depuis le dashboard par {}", asked.user);
    let renamed = send_new_name(asked.channel_id, name, &why).await;
    // Even refused, one name less is left.
    asked.redraw_panel();
    match renamed {
        Waited::Refused(_) => Err(NOT_RENAMED.into()),
        Waited::Pending => Ok(RENAMED_LATER),
        Waited::Done => {
            let action = format!("Renommer salon temporaire {former} -> {name}");
            let details = format!("Renommé de {former} à {name}.");
            asked.note(action, details).await;
            Ok(CHANGED)
        }
    }
}

/// For the role `roleId`, or for none any more.
pub async fn reserve(request: &Request) -> Result<Done, Stopped> {
    let asked = Asked::read(request).await?;
    let role_id = request.body["roleId"].as_str().filter(|id| !id.is_empty());
    let around = &asked.around;
    let (name, former, written) = {
        let _turn = turns::wait_for_channel(asked.channel_id).await;
        let open = asked.open()?;
        if role_id.is_some_and(|id| !may_reserve_for(&asked, id)) {
            return Err(UNKNOWN_ROLE.into());
        }
        let former = open::reserved_role(around.db(), asked.channel_id).await?;
        let mut channel = asked.channel().await?;
        channel.reason = format!(
            "Réservation modifiée depuis le dashboard par {}",
            asked.user
        );
        let why_former_goes = format!(
            "Réservation précédente levée depuis le dashboard par {}",
            asked.user
        );
        let change = RoleChange {
            role_id,
            former: former.as_deref(),
            why_former_goes: &why_former_goes,
            acting_id: None,
        };
        let written = change.write(around, &open, &mut channel).await;
        (channel.name, former, written)
    };
    // Even stopped halfway, the channel may have changed.
    asked.redraw_panel();
    let written = written?.ok_or(ROLE_REFUSED)?;
    written.saved?;

    let label = |id: Option<&str>| match id {
        Some(id) => format!("@{}", asked.role(id).map_or(id, |role| role.name.as_str())),
        None => "aucun".to_string(),
    };
    let next = label(role_id);
    let (action, access) = if role_id.is_some() {
        (
            format!("Réservation du salon {name} pour {next}"),
            format!("Accès restreint à {next}."),
        )
    } else {
        (
            format!("Libération de la réservation du salon {name}"),
            "Salon ouvert à tous.".to_string(),
        )
    };
    let former = label(former.as_deref());
    let details = format!("Rôle de réservation : {former} → {next}. {access}");
    asked.note(action, details).await;
    Ok(if written.is_former_out {
        CHANGED
    } else {
        FORMER_ROLE_STAYS
    })
}

fn may_reserve_for(asked: &Asked<'_>, role_id: &str) -> bool {
    let server = asked.around.server();
    let role_ids: HashSet<&str> = server.roles.iter().map(|role| role.id.as_str()).collect();
    may_be_reserved_for(role_id, server.id(), &role_ids)
}
