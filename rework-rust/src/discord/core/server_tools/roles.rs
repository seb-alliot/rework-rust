//! `/role`: a role given to several members or taken back from them, and its card
//! (`apps/bot/src/commands/moderation/role.ts`).
use runique::{prelude::*, regex::Regex};

use base_discord::{
    DiscordError,
    members::roles::{give, take},
    requests::messages::Message,
    rights::reach::{by_height, outranks, top_role},
    server_content::server::{self, Member, Role, Server},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};
use guild_moderation::{
    admin_lock::asking::{ask_for, lock_against},
    applied_sanctions::Person,
};

use crate::{
    answers::{refuse, show, show_embed},
    cards,
};

const MOST_MEMBERS: usize = 20;
const NO_CARD: &str = "fi_error_title";

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<@!?([0-9]+)>").expect("the pattern is valid"));

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let path = call.path();
    let is_card = path == ["info"];
    let Some(guild_id) = call.guild_id.as_deref() else {
        return if is_card {
            refuse(call, NO_CARD, "fi_guild_only").await
        } else {
            refuse(call, "b2_action_impossible", "b2_guild_only").await
        };
    };
    let Some(role_id) = call.role("role").map(|role| role.id.to_string()) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    if is_card {
        return match cards::of_role(call, guild_id, &role_id).await? {
            Some(card) => show_embed(call, Message::embed(card)).await,
            None => refuse(call, NO_CARD, "fi_role_not_found").await,
        };
    }
    change(call, guild_id, &role_id, path == ["add"]).await
}

/// The members named, each once, in their order.
fn named(text: &str) -> Vec<&str> {
    let mut user_ids = Vec::new();
    for found in MENTION.captures_iter(text) {
        let user_id = found.get(1).map_or("", |id| id.as_str());
        if !user_ids.contains(&user_id) {
            user_ids.push(user_id);
        }
    }
    user_ids
}

fn mentions(user_ids: &[&str]) -> String {
    let mentions: Vec<String> = user_ids.iter().map(|id| format!("<@{id}>")).collect();
    mentions.join(", ")
}

async fn change(
    call: &CommandCall,
    guild_id: &str,
    role_id: &str,
    is_given: bool,
) -> Result<(), Failed> {
    let user_ids = named(call.text("membres").unwrap_or_default());
    if user_ids.is_empty() {
        return refuse(call, "b2_role_no_member_title", "b2_role_no_member_desc").await;
    }
    if user_ids.len() > MOST_MEMBERS {
        let most = MOST_MEMBERS.to_string();
        let why = said_with(call.lang, "b2_role_too_many_desc", &[("max", &most)]);
        return show(call, "b2_role_too_many_title", Err(why)).await;
    }

    // Read now: who holds what decides what they may do.
    let found = server::read_again(guild_id).await?;
    let bot_id = server::bot_id().await?;
    let bot = server::member(guild_id, &bot_id).await?;
    let (Some(server), Some(bot), Some(member)) =
        ((*found).as_ref(), (*bot).as_ref(), call.described_member())
    else {
        return refuse(call, "b2_err_title", "b2_role_bot_info_error").await;
    };
    let role = server.role(role_id);
    let Some(role) = role.filter(|role| !role.managed && !server.is_everyone(role)) else {
        return refuse(call, "b2_role_invalid_title", "b2_role_invalid_desc").await;
    };
    const TOO_LOW: &str = "b2_role_insufficient_title";
    if !is_above(server, bot, role) {
        return refuse(call, TOO_LOW, "b2_role_insufficient_desc").await;
    }
    // As Discord itself does: else the bot would raise who commands it.
    if !server.is_owner(&member) && !is_above(server, &member, role) {
        return refuse(call, TOO_LOW, "x1_role_rank_too_high").await;
    }

    if is_given
        && let Some(lock) = lock_against(&call.engine.db, server, &call.user_id, role).await?
    {
        let by = Person::new(call.user_id.as_str(), call.user_tag());
        for user_id in &user_ids {
            ask_for(&call.engine, server, &lock, &by, role, user_id).await?;
        }
        let warning = said(call.lang, "b2_role_admin_grant_warning");
        let pending = counted(call, "b2_role_admin_grant_pending", &user_ids, role);
        let title = said(call.lang, "b2_role_requests_sent");
        let body = format!("{warning}\n\n{pending}");
        let embed = embeds::success(call.lang, &title, body).await;
        return show_embed(call, Message::embed(embed)).await;
    }

    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for user_id in user_ids {
        match change_one(server, &member, role, user_id, is_given).await {
            Ok(true) => done.push(user_id),
            Ok(false) => failed.push(user_id),
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, role_id, "rôle non changé");
                failed.push(user_id);
            }
        }
    }
    if !done.is_empty() {
        server::forget_all_members(guild_id);
    }
    let mut lines = Vec::new();
    if !done.is_empty() {
        let text = if is_given {
            "b2_role_added"
        } else {
            "b2_role_removed"
        };
        lines.push(counted(call, text, &done, role));
    }
    if !failed.is_empty() {
        lines.push(counted(call, "b2_role_failed", &failed, role));
    }
    let body = lines.join("\n\n");
    let embed = if failed.is_empty() {
        let title = said(call.lang, "b2_role_updated_title");
        embeds::success(call.lang, &title, body).await
    } else {
        let title = said(call.lang, "b2_role_partial_title");
        embeds::failure(call.lang, &title, body).await
    };
    show_embed(call, Message::embed(embed)).await
}

fn is_above(server: &Server, member: &Member, role: &Role) -> bool {
    top_role(server, member).is_some_and(|top| by_height(top, role).is_gt())
}

fn counted(call: &CommandCall, text: &str, user_ids: &[&str], role: &Role) -> String {
    let values = [
        ("role", &*format!("<@&{}>", role.id)),
        ("count", &user_ids.len().to_string()),
        ("users", &mentions(user_ids)),
    ];
    said_with(call.lang, text, &values)
}

/// `false` for who left, or whom `by` doesn't stand above: taking a role back from them
/// is refused too.
async fn change_one(
    server: &Server,
    by: &Member,
    role: &Role,
    user_id: &str,
    is_given: bool,
) -> Result<bool, DiscordError> {
    let guild_id = server.id();
    let Some(target) = server::ask_member(guild_id, user_id).await? else {
        return Ok(false);
    };
    if by.id() != user_id && !outranks(server, by, &target) {
        return Ok(false);
    }
    if is_given {
        give(guild_id, user_id, &role.id, "").await?;
    } else {
        take(guild_id, user_id, &role.id, "").await?;
    }
    Ok(true)
}
