//! A click on a button of a menu (`handleRoleToggleInteraction`): which menu it is on,
//! the answer to the member, and what follows it.
use runique::prelude::tracing;

use super::{
    bot_access::BotAccess,
    click_counts,
    role_change::{Asked, change_role},
    staff_alerts,
};
use base_discord::{Refusal, requests::messages::Message};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_community_life::reaction_role_menu::Model;
use guild_reaction_roles::menu_buttons;

/// What the name of a button says: `role_toggle:<role>:<place>[:<menu>]`. The place is
/// missing from the oldest messages; the menu is on its copies, in the welcome threads.
struct Named<'a> {
    role_id: &'a str,
    place: Option<usize>,
    menu_id: Option<&'a str>,
}

impl<'a> Named<'a> {
    fn read(custom_id: &'a str) -> Self {
        let mut parts = custom_id.split(':').skip(1);
        Self {
            role_id: parts.next().unwrap_or_default(),
            place: parts.next().and_then(|place| place.parse().ok()),
            menu_id: parts.next().filter(|id| !id.is_empty()),
        }
    }
}

pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    // Before anything is read: Discord may slow the changes of roles beyond the three
    // seconds it leaves.
    call.answer_later_privately().await?;
    let done = answer_on_menu(call).await;
    let Err(error) = done else {
        return Ok(());
    };
    let guild_id = call.guild_id.as_deref();
    tracing::error!(%error, guild_id, custom_id = %call.custom_id, "bascule de rôle échouée");
    tell(call, said(call.lang, "reactionroles_error")).await
}

async fn tell(call: &ComponentCall, text: String) -> Result<(), Failed> {
    call.edit_answer(&Message::text(text)).await
}

/// The member is answered first, then the click is counted and the staff told.
async fn answer_on_menu(call: &ComponentCall) -> Result<(), Failed> {
    let named = Named::read(&call.custom_id);
    let menu = match call.guild_id.as_deref() {
        Some(guild_id) => menu_of(call, guild_id, &named)
            .await?
            .map(|menu| (guild_id, menu)),
        None => None,
    };
    let button = menu.as_ref().and_then(|(guild_id, menu)| {
        let button = menu_buttons::clicked(menu, named.role_id, named.place)?;
        Some((*guild_id, menu, button))
    });
    let Some((guild_id, menu, button)) = button else {
        return tell(call, said(call.lang, "reactionroles_panel_inactive")).await;
    };
    if call.member.is_none() {
        return tell(call, said(call.lang, "reactionroles_member_missing")).await;
    }

    let mut access = BotAccess::kept(guild_id).await.map_err(Refusal::from)?;
    let asked = Asked {
        guild_id,
        menu,
        role_id: named.role_id,
        only_gives: menu_buttons::only_gives(menu, button),
    };
    let outcome = change_role(call, &asked, &mut access).await?;
    // The roles did change: an answer that doesn't leave isn't a failed click.
    if let Err(error) = tell(call, outcome.told).await {
        tracing::warn!(%error, guild_id, "réponse au clic de rôle non envoyée");
    }

    let engine = &call.engine;
    let settings = call.settings.as_ref();
    if settings.is_some_and(|settings| settings.analytics_enabled) {
        click_counts::count(&engine.db, guild_id, &menu.id, outcome.changes).await;
    }
    if let (Some(blocker), Some(owner_id)) = (outcome.blocked, access.owner_id()) {
        let role = access.role(named.role_id);
        let role = staff_alerts::BlockedRole {
            id: named.role_id,
            name: role.map_or(named.role_id, |role| role.name.as_str()),
            blocker,
        };
        staff_alerts::tell_role_blocked(engine, guild_id, owner_id, &menu.title, &role).await;
    }
    Ok(())
}

/// A copy names its menu; the message published from the dashboard is known by itself.
async fn menu_of(
    call: &ComponentCall,
    guild_id: &str,
    named: &Named<'_>,
) -> Result<Option<Model>, Failed> {
    let db = &call.engine.db;
    if let Some(menu_id) = named.menu_id {
        return Ok(menu_buttons::menu_named(db, guild_id, menu_id).await?);
    }
    let Some(message) = &call.message else {
        return Ok(None);
    };
    let message_id = message.id.to_string();
    Ok(menu_buttons::menu_under(db, guild_id, &message_id).await?)
}
