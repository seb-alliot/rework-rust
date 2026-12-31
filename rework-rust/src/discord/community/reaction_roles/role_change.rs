//! What a click does of the member's roles: the one of the button is given, taken back, or
//! takes the place of the others of the menu.
use super::{
    bot_access::{Blocker, BotAccess},
    click_counts::Change,
    one_at_a_time::{Given, take_others, wait_for_turn},
};
use base_discord::{Refusal, members::roles};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_community_life::reaction_role_menu::Model;
use guild_core::language;
use guild_reaction_roles::menu_buttons::is_exclusive;

/// The button clicked.
pub struct Asked<'a> {
    pub guild_id: &'a str,
    pub menu: &'a Model,
    pub role_id: &'a str,
    /// It never takes its role back.
    pub only_gives: bool,
}

pub struct Outcome {
    /// What the member reads.
    pub told: String,
    pub changes: Vec<(String, Change)>,
    /// Why the role can't change hands: the staff is told.
    pub blocked: Option<Blocker>,
}

impl Outcome {
    fn only_told(told: String) -> Self {
        Self {
            told,
            changes: Vec::new(),
            blocked: None,
        }
    }
}

fn mention(role_id: &str) -> String {
    format!("<@&{role_id}>")
}

/// `access` is read again when the role seems out of reach.
pub async fn change_role(
    call: &ComponentCall,
    asked: &Asked<'_>,
    access: &mut BotAccess,
) -> Result<Outcome, Failed> {
    let Asked {
        guild_id,
        menu,
        role_id,
        ..
    } = *asked;
    let told = |key: &str| said_with(call.lang, key, &[("role", &mention(role_id))]);
    // As the member saw them when they clicked.
    let has_role = call.role_ids.iter().any(|id| id == role_id);
    if has_role && asked.only_gives {
        return Ok(Outcome::only_told(told("reactionroles_role_kept")));
    }

    let mut blocked = access.blocker(role_id).map_err(Refusal::from)?;
    if blocked.is_some() {
        // The staff may have just put it right.
        *access = BotAccess::now(guild_id).await.map_err(Refusal::from)?;
        blocked = access.blocker(role_id).map_err(Refusal::from)?;
    }
    let may_change = has_role || access.may_be_given_by_button(role_id);
    if blocked.is_some() || !may_change {
        return Ok(Outcome {
            blocked,
            ..Outcome::only_told(said(call.lang, "reactionroles_role_unavailable"))
        });
    }

    // The audit log names the menu: the staff knows where a role comes from.
    let lang = language::chosen(&call.engine.db, guild_id).await;
    let reason = said_with(lang, "reactionroles_audit_reason", &[("menu", &menu.title)]);
    let _turn = if is_exclusive(menu) {
        Some(wait_for_turn(&call.user_id, &menu.id).await)
    } else {
        None
    };
    if !has_role {
        return give(call, asked, access, &reason).await;
    }
    let taken = roles::take(guild_id, &call.user_id, role_id, &reason).await;
    taken.map_err(Refusal::from)?;
    Ok(Outcome {
        changes: vec![(role_id.to_string(), Change::Removed)],
        ..Outcome::only_told(told("reactionroles_role_removed"))
    })
}

/// Gives the role, then takes the others when the menu allows one at a time: should they
/// stay, the member has two roles rather than none.
async fn give(
    call: &ComponentCall,
    asked: &Asked<'_>,
    access: &BotAccess,
    reason: &str,
) -> Result<Outcome, Failed> {
    let given = Given {
        guild_id: asked.guild_id,
        user_id: &call.user_id,
        role_id: asked.role_id,
        had: &call.role_ids,
    };
    let done = roles::give(given.guild_id, given.user_id, given.role_id, reason).await;
    done.map_err(Refusal::from)?;
    let previous = if is_exclusive(asked.menu) {
        take_others(&given, asked.menu, access, reason).await
    } else {
        Vec::new()
    };

    let role = mention(given.role_id);
    let told = if previous.is_empty() {
        said_with(call.lang, "reactionroles_role_added", &[("role", &role)])
    } else {
        let mentions: Vec<String> = previous.iter().map(|id| mention(id)).collect();
        let previous = mentions.join(", ");
        said_with(
            call.lang,
            "reactionroles_role_swapped",
            &[("role", &role), ("previous", &previous)],
        )
    };
    let taken = previous.into_iter().map(|id| (id, Change::Removed));
    let changes = [(given.role_id.to_string(), Change::Added)];
    Ok(Outcome {
        changes: changes.into_iter().chain(taken).collect(),
        ..Outcome::only_told(told)
    })
}
