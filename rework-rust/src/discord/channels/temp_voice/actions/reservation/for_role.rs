//! Reserving the channel for a role, or for none any more.
use std::collections::HashSet;

use guild_temp_voice::{acting::Action, open, reservation::Offer, rights::may_be_reserved_for};

use super::{overflow, role_change::RoleChange};
use crate::{
    actions::{Begun, Stop, allowed, begin},
    clicks::click::Click,
    panel::icons::{SHIELD, UNLOCK},
    texts::{panel, panel_with},
};

pub enum Wish {
    /// For the role, or for none when it is already for this one.
    Toggle(String),
    For(Option<String>),
}

struct Reserved {
    role_id: Option<String>,
    /// The former role lost its access, and the new one is written down.
    is_whole: bool,
}

/// `chosen` in the menu, empty once the tick is taken off.
pub async fn chosen(click: &mut Click<'_>, chosen: &str) -> Result<(), Stop> {
    allowed(click, Action::Reserve)?;
    if !chosen.is_empty() && !may_reserve_for(click, chosen) {
        let why = panel(click.around.lang, "err_role_not_usable");
        return Err(Stop::Told(why));
    }
    let role_id = (!chosen.is_empty()).then(|| chosen.to_string());
    apply(click, Wish::For(role_id)).await
}

/// The menu may be older than the settings, or than the roles of who clicks: what it
/// offers is judged again.
fn may_reserve_for(click: &Click<'_>, chosen: &str) -> bool {
    let server = click.around.server();
    let role_ids: HashSet<&str> = server.roles.iter().map(|role| role.id.as_str()).collect();
    let is_offered = match &click.offer {
        Offer::AnyRole => true,
        Offer::Role(role_id) => role_id == chosen,
        // All gone, the menu is that of the whole server.
        Offer::OneOf(offered) => {
            let is_left = |id: &String| role_ids.contains(id.as_str());
            offered.iter().any(|id| id == chosen) || !offered.iter().any(is_left)
        }
        Offer::Members | Offer::Nothing => false,
    };
    is_offered && may_be_reserved_for(chosen, server.id(), &role_ids)
}

pub async fn apply(click: &mut Click<'_>, wish: Wish) -> Result<(), Stop> {
    let written = write(click, wish).await;
    click.refresh_after(&written);
    let Reserved { role_id, is_whole } = written?;
    let Some(role_id) = role_id else {
        let name = if is_whole {
            "reservation_cleared"
        } else {
            "reservation_cleared_partial"
        };
        click.answers.tell(click.text(UNLOCK, name)).await;
        return Ok(());
    };
    let name = if is_whole {
        "reserved_ok"
    } else {
        "reserved_partial"
    };
    let text = panel_with(click.around.lang, name, &[("role", &role_id)]);
    click.answers.tell(click.icons.before(SHIELD, &text)).await;
    // Those already there without the role could no longer come in.
    overflow::after_reserving(click, &role_id).await;
    Ok(())
}

async fn write(click: &mut Click<'_>, wish: Wish) -> Result<Reserved, Stop> {
    let Begun {
        mut channel,
        turn: _turn,
    } = begin(click, Action::Reserve).await?;
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    let lang = around.lang;
    let former = open::reserved_role(around.db(), channel_id).await?;
    let role_id = match wish {
        Wish::Toggle(role_id) if former.as_ref() == Some(&role_id) => None,
        Wish::Toggle(role_id) => Some(role_id),
        Wish::For(role_id) => role_id,
    };
    let why_former_goes = panel(lang, "audit_prev_reservation");
    let change = RoleChange {
        role_id: role_id.as_deref(),
        former: former.as_deref(),
        why_former_goes: &why_former_goes,
        acting_id: Some(&click.call.user_id),
    };
    let Some(written) = change.write(around, &click.open, &mut channel).await? else {
        return Err(Stop::Told(panel(lang, "err_role_denied")));
    };
    let is_whole = written.is_former_out && written.saved.is_ok();
    Ok(Reserved { role_id, is_whole })
}
