//! `/staff-panel`: what is posted in the channels of the staff, the roles it may take, its
//! duty and its useful commands (`apps/bot/src/commands/moderation/staffPanel.ts`).
use runique::prelude::*;

use base_discord::{
    members::roles,
    requests::messages::{
        Message,
        components::{Button, Component, Style},
        post_or_why,
    },
    server_content::{
        channels::to_write_in,
        server::{self, Role},
    },
};
use base_writing::sent_values::shortened;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{CommandCall, ComponentCall},
};

use crate::{
    answers::{refuse, show},
    duty::{self, REFUSED, unusable},
    self_service::can_be_taken,
};

/// The role follows.
pub const ROLE_BUTTON: &str = "modtools:role:";
const OFFERED: [&str; 5] = ["role1", "role2", "role3", "role4", "role5"];
const COLOR: u32 = 0x63_66_f1;
/// Discord refuses a longer button.
const LONGEST_LABEL: usize = 80;
const REASON: &str = "Kotbo : panneau de rôles du staff";

pub async fn post_one(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    if !call.is_privileged {
        return refuse(call, REFUSED, "mt_admin_only").await;
    }
    let (kind, buttons) = match call.path().as_slice() {
        ["roles"] => match offered_roles(call, guild_id).await? {
            Ok(buttons) => ("roles", buttons),
            Err(why) => return show(call, REFUSED, Err(why)).await,
        },
        ["duty"] => ("duty", duty_buttons(call)),
        _ => ("commands", Vec::new()),
    };

    let chosen = call
        .channel("channel")
        .map(|channel| channel.id.to_string());
    let Some(channel_id) = chosen.or_else(|| call.channel_ids.first().cloned()) else {
        return Ok(());
    };
    let place = format!("<#{channel_id}>");
    let failed = || said_with(call.lang, "mt_panel_post_failed", &[("channel", &place)]);
    let posted = match to_write_in(guild_id, &channel_id).await? {
        Some(_) => post_or_why(&channel_id, &drawn(call, kind, buttons)).await,
        None => return show(call, REFUSED, Err(failed())).await,
    };
    let told = match posted {
        Ok(_) => Ok(said_with(
            call.lang,
            "mt_panel_posted",
            &[("channel", &place)],
        )),
        Err(refusal) => {
            let failure = Failed::from(refusal);
            tracing::warn!(%failure, guild_id, channel_id, "panneau du staff non posté");
            Err(failure.told_or(failed))
        }
    };
    show(call, REFUSED, told).await
}

fn drawn(call: &CommandCall, kind: &str, buttons: Vec<Button>) -> Message {
    let say = |part: &str| said(call.lang, &format!("mt_panel_{kind}_{part}"));
    let mut parts = vec![Component::text(format!(
        "### {}\n{}",
        say("title"),
        say("body")
    ))];
    if !buttons.is_empty() {
        parts.push(Component::separator(true));
        parts.push(Component::buttons(buttons));
    }
    Message::components(vec![Component::container(Some(COLOR), parts)])
}

fn duty_buttons(call: &CommandCall) -> Vec<Button> {
    let button = |step: &str, style: Style| {
        let label = said(call.lang, &format!("mt_panel_duty_{step}_button"));
        Button::new(style, format!("{}{step}", duty::BUTTON), label)
    };
    vec![
        button("on", Style::Success),
        button("off", Style::Secondary),
    ]
}

/// A button for each role chosen, or why one of them can't be offered.
async fn offered_roles(
    call: &CommandCall,
    guild_id: &str,
) -> Result<Result<Vec<Button>, String>, Failed> {
    let mut role_ids: Vec<String> = Vec::new();
    for role in OFFERED.iter().filter_map(|name| call.role(name)) {
        let role_id = role.id.to_string();
        if !role_ids.contains(&role_id) {
            role_ids.push(role_id);
        }
    }
    let found = server::read_again(guild_id).await?;
    let (Some(server), Some(member)) = ((*found).as_ref(), call.described_member()) else {
        return Ok(Err(said(call.lang, "fi_role_not_found")));
    };
    let mut buttons = Vec::new();
    for role_id in &role_ids {
        let Some(role) = server.role(role_id) else {
            return Ok(Err(said(call.lang, "fi_role_not_found")));
        };
        if !can_be_taken(server, role, Some(&member)).await? {
            return Ok(Err(unusable(call, role)));
        }
        buttons.push(button_of(role));
    }
    Ok(Ok(buttons))
}

fn button_of(role: &Role) -> Button {
    let label = shortened(&role.name, LONGEST_LABEL);
    Button::new(Style::Secondary, format!("{ROLE_BUTTON}{}", role.id), label)
}

/// Gives the role of the button to who has it not, and takes it back from who has it.
pub async fn take_or_leave(call: &ComponentCall) -> Result<(), Failed> {
    let role_id = call.custom_id.strip_prefix(ROLE_BUTTON);
    let (Some(guild_id), Some(role_id)) = (call.guild_id.as_deref(), role_id) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let found = server::server(guild_id).await?;
    let chosen = (*found).as_ref().and_then(|server| {
        let role = server.role(role_id)?;
        Some((server, role))
    });
    let Some((server, role)) = chosen else {
        return refuse(call, REFUSED, "mt_panel_role_gone").await;
    };
    // What it gives may have changed since the panel was posted.
    if !can_be_taken(server, role, None).await? {
        return show(call, REFUSED, Err(unusable(call, role))).await;
    }
    let has_it = call.role_ids.contains(&role.id);
    let changed = if has_it {
        roles::take(guild_id, &call.user_id, role_id, REASON).await
    } else {
        roles::give(guild_id, &call.user_id, role_id, REASON).await
    };
    let told = match changed {
        Ok(()) => {
            server::forget_all_members(guild_id);
            let done = if has_it {
                "mt_panel_role_removed"
            } else {
                "mt_panel_role_added"
            };
            let mention = format!("<@&{role_id}>");
            Ok(said_with(call.lang, done, &[("role", &mention)]))
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, role_id, "rôle du panneau non changé");
            Err(Failed::from(error).told_or(|| said(call.lang, "mt_duty_failed")))
        }
    };
    show(call, REFUSED, told).await
}
