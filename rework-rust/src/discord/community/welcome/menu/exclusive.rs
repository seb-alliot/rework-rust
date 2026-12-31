//! The choices that replace one another: taking the role of a group takes the others of
//! the group back.
use runique::prelude::{HashSet, tracing};

use super::roles::Click;
use base_discord::{Refusal, members::roles, server_content::server};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    turns::wait_for_turn,
};
use entities_servers::welcome_menu_page::Model as Page;
use guild_welcome::thread::pages_of;

pub async fn choose(click: &Click<'_>) -> Result<String, Failed> {
    let (guild_id, role_id) = (click.guild_id, click.role_id);
    let (lang, user_id) = (click.call.lang, click.call.user_id.as_str());
    let group = key_of(click.page);
    if group.is_empty() {
        return Ok(said(lang, "x6_wthread_excl_no_group"));
    }
    let _turn = wait_for_turn(format!("{guild_id}:{user_id}:{group}")).await;

    let pages = pages_of(&click.call.engine.db, guild_id).await?;
    let mut seen = HashSet::new();
    let others: Vec<&str> = pages
        .iter()
        .filter(|page| page.action_type == "ROLE" && page.role_action == "EXCLUSIVE")
        .filter(|page| key_of(page) == group)
        .filter_map(|page| page.role_id.as_deref())
        .filter(|id| !id.is_empty() && *id != role_id && seen.insert(*id))
        .collect();
    if others.is_empty() {
        return Ok(said(lang, "x6_wthread_excl_two_roles"));
    }

    // Asked now: the click before this one may have just changed them.
    let member = server::ask_member(guild_id, user_id)
        .await
        .map_err(Refusal::from)?;
    let Some(member) = member else {
        return Ok(said(lang, "x6_wthread_role_error"));
    };
    let has_role = member.has_role(role_id);
    let held: Vec<&str> = others
        .into_iter()
        .filter(|id| member.has_role(id))
        .collect();
    let stuck = held
        .iter()
        .filter_map(|id| click.around.role(id))
        .find(|role| click.around.is_out_of_reach(role));
    if let Some(role) = stuck {
        return Ok(click.said_of("x6_wthread_excl_cannot_remove", &role.id));
    }
    if has_role && held.is_empty() {
        return Ok(click.said_of("x6_wthread_excl_already", role_id));
    }

    let written = click.page.role_group.as_deref().unwrap_or_default();
    if !has_role {
        let reason = said_with(lang, "x6_wthread_reason_excl", &[("group", written)]);
        click.give(&reason).await?;
    }
    if !held.is_empty() {
        let reason = said_with(lang, "x6_wthread_reason_replace", &[("group", written)]);
        // All at once: none is taken when one can't be.
        let taken = roles::give_and_take(guild_id, user_id, &[], &held, &reason).await;
        if let Err(error) = taken {
            if !has_role {
                let reason = said(lang, "x6_wthread_reason_rollback");
                let undone = roles::take(guild_id, user_id, role_id, &reason).await;
                if let Err(error) = undone {
                    tracing::warn!(%error, guild_id, user_id, role_id, "choix exclusif non annulé");
                }
            }
            return Err(Refusal::from(error).into());
        }
    }

    let names: Vec<String> = held.iter().map(|id| format!("<@&{id}>")).collect();
    let removed = match names.len() {
        0 => String::new(),
        1 => said_with(lang, "x6_wthread_excl_removed_one", &[("roles", &names[0])]),
        _ => {
            let names = names.join(", ");
            said_with(lang, "x6_wthread_excl_removed_many", &[("roles", &names)])
        }
    };
    let role = format!("<@&{role_id}>");
    Ok(said_with(
        lang,
        "x6_wthread_excl_chosen",
        &[("role", &role), ("removed", &removed)],
    ))
}

/// The group of the choice, however its name is spaced or capitalised.
fn key_of(page: &Page) -> String {
    let name = page.role_group.as_deref().unwrap_or_default();
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}
