//! `/nick`: names a member on the server, or gives them back the name of their account.
// Bot: nick.ts.
use twilight_model::guild::Permissions;

use crate::{
    rights::{has, refuse},
    stopped::Stopped,
};
use base_discord::{
    DiscordError,
    members::nickname_and_voice::rename,
    requests::messages::Message,
    rights::reach::{BotReach, by_height, top_role},
    server_content::server::{self, Member, Server},
};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::CommandCall};
use guild_moderation::bot_texts::said;

const TITLE: &str = "mt_error_title";

pub async fn nick(call: &CommandCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(target)) = (call.guild_id.as_deref(), call.member("member")) else {
        return Ok(());
    };
    if !has(call, Permissions::MANAGE_NICKNAMES) {
        return refuse(call, "mt_no_permission").await;
    }
    call.answer_later_privately().await?;
    let user_id = target.user.id.to_string();
    let embed = match change(call, guild_id, &user_id).await {
        Ok(done) => embeds::success(call.lang, &done, String::new()).await,
        Err(stopped) => stopped.shown(call.lang, TITLE, "mt_nick_failed").await,
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// Gives what is told of it.
async fn change(call: &CommandCall, guild_id: &str, user_id: &str) -> Result<String, Stopped> {
    let refused = |why: &str| Stopped::refused(call.lang, TITLE, why);
    let Some(target) = server::ask_member(guild_id, user_id).await? else {
        return Err(refused("mt_nick_not_member"));
    };
    let known = server::server(guild_id).await?;
    let server = (*known).as_ref().ok_or(DiscordError::Refused(404))?;
    let moderator = call.described_member();
    if !moderator.is_some_and(|moderator| may_name(server, &moderator, &target)) {
        return Err(refused("mt_nick_hierarchy"));
    }
    if !is_within_reach(server, guild_id, &target).await? {
        return Err(refused("mt_nick_bot_cannot"));
    }

    let name = call.text("nickname").map(str::trim);
    let name = name.filter(|name| !name.is_empty());
    let moderator = call.user_tag();
    let reason = said(call.lang, "mt_nick_audit", &[("moderator", &moderator)]);
    rename(guild_id, user_id, name, &reason).await?;

    let member = format!("<@{user_id}>");
    Ok(match name {
        Some(name) => {
            let name = as_written(name);
            let values = [("member", member.as_str()), ("nickname", &name)];
            said(call.lang, "mt_nick_set", &values)
        }
        None => said(call.lang, "mt_nick_reset", &[("member", &member)]),
    })
}

/// Everybody may name themselves; the roles decide for the others.
fn may_name(server: &Server, moderator: &Member, target: &Member) -> bool {
    if moderator.id() == target.id() || server.is_owner(moderator) {
        return true;
    }
    match (top_role(server, moderator), top_role(server, target)) {
        (Some(own), Some(theirs)) => by_height(own, theirs).is_gt(),
        _ => false,
    }
}

/// The bot can name itself, and those below it.
async fn is_within_reach(
    server: &Server,
    guild_id: &str,
    target: &Member,
) -> Result<bool, DiscordError> {
    if server.is_owner(target) {
        return Ok(false);
    }
    if server::bot_id().await? == target.id() {
        return Ok(true);
    }
    Ok(BotReach::on(guild_id).await?.is_over(target))
}

/// Without what Discord would take for formatting.
fn as_written(name: &str) -> String {
    let mut written = String::with_capacity(name.len());
    for letter in name.chars() {
        if matches!(letter, '*' | '_' | '`' | '~' | '|' | '\\') {
            written.push('\\');
        }
        written.push(letter);
    }
    written
}
