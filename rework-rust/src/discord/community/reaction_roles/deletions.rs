//! A role or a message of a menu deleted on Discord: the staff is told at once, rather than
//! at the first member who clicks for nothing.
use twilight_model::gateway::event::Event;

use super::{bot_access::Blocker, staff_alerts};
use base_discord::{Refusal, server_content::server};
use discord_shared::{checks::failures::Failed, module::Heard};
use guild_reaction_roles::menu_buttons::{forget_messages, label_of, menus_giving};

pub async fn follow_role(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::RoleDelete(deleted)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let role_id = deleted.role_id.to_string();
    // Discord tells no name: the server as last read may still have the role.
    let kept = server::kept_server(guild_id);
    let menus = menus_giving(&heard.engine.db, guild_id, &role_id).await?;
    if menus.is_empty() {
        return Ok(());
    }
    let server = server::read_again(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = &*server else {
        return Ok(());
    };
    let roles = kept.iter().flat_map(|kept| kept.iter());
    let role = roles
        .flat_map(|server| &server.roles)
        .find(|role| role.id == role_id);
    let label = || menus.iter().find_map(|menu| label_of(menu, &role_id));
    let titles: Vec<&str> = menus.iter().map(|menu| menu.title.as_str()).collect();
    let blocked = staff_alerts::BlockedRole {
        id: &role_id,
        name: role
            .map(|role| role.name.as_str())
            .or_else(label)
            .unwrap_or(&role_id),
        blocker: Blocker::Missing,
    };
    staff_alerts::tell_role_blocked(
        &heard.engine,
        guild_id,
        server.owner_id(),
        &titles.join(", "),
        &blocked,
    )
    .await;
    Ok(())
}

/// The bot forgets a message before it deletes it itself: only what somebody else deletes
/// is found here.
pub async fn follow_messages(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    let message_ids: Vec<String> = match &heard.event {
        Event::MessageDelete(deleted) => vec![deleted.id.to_string()],
        Event::MessageDeleteBulk(deleted) => deleted.ids.iter().map(ToString::to_string).collect(),
        _ => return Ok(()),
    };
    let menus = forget_messages(&heard.engine.db, guild_id, message_ids).await?;
    if menus.is_empty() {
        return Ok(());
    }
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = &*server else {
        return Ok(());
    };
    for menu in &menus {
        staff_alerts::tell_message_deleted(
            &heard.engine,
            guild_id,
            server.owner_id(),
            &menu.id,
            &menu.title,
        )
        .await;
    }
    Ok(())
}
