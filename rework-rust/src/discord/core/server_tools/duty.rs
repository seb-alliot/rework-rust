//! `/duty`: the staff says whether it is on duty, by a role members and staff can see
//! (`apps/bot/src/commands/moderation/duty.ts`). The panel of `/staff-panel` has the same
//! two buttons.
use runique::prelude::*;
use twilight_model::guild::Permissions;

use base_database::{data_server::data_server_of, db::create_or_change};
use base_discord::{
    members::roles,
    requests::messages::Message,
    server_content::server::{self, Role},
};
use base_redis::shared_with_bot::forget_server_at_once;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::{Call, CommandCall, ComponentCall},
};
use entities_servers::guild;
use entities_team::staff_member;

use crate::{
    answers::{Told, refuse, show, show_embed},
    self_service::can_be_taken,
};

/// `on` or `off` follows.
pub const BUTTON: &str = "modtools:duty:";
pub const REFUSED: &str = "mt_error_title";
const MOST_LISTED: usize = 40;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    match call.path().as_slice() {
        ["role"] => choose_role(call, guild_id).await,
        ["list"] => list(call, guild_id).await,
        path => {
            let told = change(call, guild_id, path == ["start"]).await?;
            show(call, REFUSED, told).await
        }
    }
}

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let is_starting = call.custom_id.strip_prefix(BUTTON) == Some("on");
    let told = change(call, guild_id, is_starting).await?;
    show(call, REFUSED, told).await
}

/// What the server chose: the role of who is on duty, then that of its moderators.
async fn chosen_roles(db: &ADb, guild_id: &str) -> Result<(Option<String>, Option<String>), DbErr> {
    let chosen = search!(guild::Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([guild::Column::OnDutyRoleId, guild::Column::ModeratorRoleId])
        .into_tuple()
        .one(db)
        .await?;
    Ok(chosen.unwrap_or_default())
}

/// Whether who calls is of the staff: they may moderate, have the role of the moderators,
/// or are in the directory without being suspended.
async fn is_of_staff(
    call: &Call,
    guild_id: &str,
    moderator_role: Option<&String>,
) -> Result<bool, DbErr> {
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    let may_moderate = Permissions::ADMINISTRATOR | Permissions::MODERATE_MEMBERS;
    if permissions.is_some_and(|permissions| permissions.intersects(may_moderate))
        || moderator_role.is_some_and(|role| call.role_ids.contains(role))
    {
        return Ok(true);
    }
    let db = &call.engine.db;
    let home = data_server_of(db, guild_id, staff_member::Entity).await;
    let user_id = call.user_id.as_str();
    let known =
        search!(staff_member::Entity => GuildId eq home, UserId eq user_id, SuspendedAt isnull)
            .count(db)
            .await?;
    Ok(known > 0)
}

/// Gives or takes back the role of who is on duty.
async fn change(call: &Call, guild_id: &str, is_starting: bool) -> Result<Told, Failed> {
    let say = |text: &str| said(call.lang, &format!("mt_duty_{text}"));
    let (on_duty, moderator) = chosen_roles(&call.engine.db, guild_id).await?;
    let found = server::server(guild_id).await?;
    let chosen = (*found).as_ref().and_then(|server| {
        let role = server.role(on_duty.as_deref()?)?;
        Some((server, role))
    });
    let Some((server, role)) = chosen else {
        return Ok(Err(say("no_role")));
    };
    if !is_of_staff(call, guild_id, moderator.as_ref()).await? {
        return Ok(Err(say("not_staff")));
    }
    if !can_be_taken(server, role, None).await? {
        return Ok(Err(unusable(call, role)));
    }
    match (is_starting, call.role_ids.contains(&role.id)) {
        (true, true) => return Ok(Ok(say("already_on"))),
        (false, false) => return Ok(Ok(say("already_off"))),
        _ => {}
    }
    let changed = if is_starting {
        roles::give(guild_id, &call.user_id, &role.id, "Kotbo : en service").await
    } else {
        roles::take(guild_id, &call.user_id, &role.id, "Kotbo : hors service").await
    };
    if let Err(error) = changed {
        tracing::warn!(%error, guild_id, "rôle « En service » non changé");
        return Ok(Err(Failed::from(error).told_or(|| say("failed"))));
    }
    // `/duty list` counts who has the role.
    server::forget_all_members(guild_id);
    Ok(Ok(say(if is_starting { "on" } else { "off" })))
}

/// Why the role isn't given here.
pub fn unusable(call: &Call, role: &Role) -> String {
    let mention = format!("<@&{}>", role.id);
    said_with(call.lang, "mt_role_unusable", &[("role", &mention)])
}

async fn choose_role(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    if !call.is_privileged {
        return refuse(call, REFUSED, "mt_admin_only").await;
    }
    let Some(role_id) = call.role("role").map(|role| role.id.to_string()) else {
        return Ok(());
    };
    let found = server::read_again(guild_id).await?;
    let member = call.described_member();
    let chosen = (*found).as_ref().and_then(|server| {
        let role = server.role(&role_id)?;
        Some((server, role))
    });
    let (Some((server, role)), Some(member)) = (chosen, member) else {
        return refuse(call, REFUSED, "fi_role_not_found").await;
    };
    if !can_be_taken(server, role, Some(&member)).await? {
        return show(call, REFUSED, Err(unusable(call, role))).await;
    }
    let settings = guild::ActiveModel {
        id: Set(guild_id.to_string()),
        on_duty_role_id: Set(Some(role_id.clone())),
        ..Default::default()
    };
    create_or_change(&call.engine.db, settings, &[guild::Column::Id]).await?;
    forget_server_at_once(&call.engine, guild_id).await;
    let mention = format!("<@&{role_id}>");
    let done = said_with(call.lang, "mt_duty_role_set", &[("role", &mention)]);
    show(call, REFUSED, Ok(done)).await
}

async fn list(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (on_duty, _) = chosen_roles(&call.engine.db, guild_id).await?;
    let found = server::server(guild_id).await?;
    let server = (*found).as_ref();
    let Some(role_id) = on_duty.filter(|id| server.is_some_and(|server| server.role(id).is_some()))
    else {
        return refuse(call, REFUSED, "mt_duty_no_role").await;
    };
    let members = server::all_members(guild_id).await?;
    let on_duty = members.iter().filter(|member| member.has_role(&role_id));
    let on_duty: Vec<String> = on_duty
        .map(|member| format!("<@{}>", member.id()))
        .collect();
    let count = on_duty.len().to_string();
    let body = if on_duty.is_empty() {
        said(call.lang, "mt_duty_list_empty")
    } else {
        on_duty[..on_duty.len().min(MOST_LISTED)].join(" · ")
    };
    let title = said_with(call.lang, "mt_duty_list_title", &[("count", &count)]);
    let embed = embeds::info(call.lang, &title, body).await;
    show_embed(call, Message::embed(embed)).await
}
