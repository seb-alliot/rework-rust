//! `/invites info`: where an invitation leads, to any server; for one of this server, also
//! what it gives and how much it served.
use runique::prelude::*;

use super::{ending, mentions_of, yes_or_no};
use base_discord::{
    DiscordError,
    requests::{
        api::as_bot,
        messages::{Embed, Message},
    },
    server_content::{invitations, server::User},
};
use base_discord_people::identities::server_icon;
use base_writing::sent_values::date_in;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use entities_measures::guild_invite;

const ICON_SIZE: u16 = 128;

/// What Discord tells of an invitation to who holds its code.
#[derive(Deserialize)]
struct Found {
    code: String,
    #[serde(default)]
    guild: Option<LeadsTo>,
    #[serde(default)]
    channel: Option<Channel>,
    #[serde(default)]
    inviter: Option<User>,
    #[serde(default)]
    expires_at: Option<String>,
    #[serde(default)]
    approximate_member_count: Option<i64>,
    #[serde(default)]
    approximate_presence_count: Option<i64>,
}

#[derive(Deserialize)]
struct LeadsTo {
    id: String,
    name: String,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Deserialize)]
struct Channel {
    #[serde(default)]
    name: Option<String>,
}

type Field = (String, String, bool);

pub async fn info(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let typed = call.text("code").unwrap_or_default();
    let found = match code_in(typed) {
        Some(code) => ask(code).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "invitation illisible");
            None
        }),
        None => None,
    };
    let Some(found) = found else {
        let refusal = Message::text(said(call.lang, "inv_err_not_found"));
        return call.edit_answer(&refusal).await;
    };
    let mut fields = said_by_discord(call, &found);
    if found
        .guild
        .as_ref()
        .is_some_and(|guild| guild.id == guild_id)
    {
        fields.extend(known_here(call, guild_id, &found.code).await?);
    }
    let icon = found.guild.as_ref().and_then(|guild| {
        let hash = guild.icon.as_deref()?;
        Some(server_icon(&guild.id, hash, ICON_SIZE))
    });
    let embed = Embed {
        title: said_with(call.lang, "inv_info_title", &[("code", &found.code)]),
        url: Some(format!("https://discord.gg/{}", found.code)),
        color: PRIMARY,
        fields,
        thumbnail: icon,
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// The code alone, out of a whole address too.
fn code_in(typed: &str) -> Option<&str> {
    let address = typed.trim().split(['?', '#']).next()?;
    let code = address.trim_end_matches('/').rsplit('/').next()?;
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    ((2..=32).contains(&code.len()) && code.bytes().all(is_plain)).then_some(code)
}

async fn ask(code: &str) -> Result<Option<Found>, DiscordError> {
    let path = format!("/invites/{code}?with_counts=true&with_expiration=true");
    match as_bot(&path).await {
        Ok(found) => Ok(Some(found)),
        Err(DiscordError::Refused(404)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn said_by_discord(call: &CommandCall, found: &Found) -> Vec<Field> {
    let lang = call.lang;
    let unknown = || said(lang, "inv_unknown");
    let guild = found.guild.as_ref();
    let guild = guild.map(|guild| format!("{} (`{}`)", guild.name, guild.id));
    let channel = found.channel.as_ref();
    let channel = channel.and_then(|channel| Some(format!("#{}", channel.name.as_ref()?)));
    let inviter = found.inviter.as_ref();
    let inviter = inviter.map(|inviter| format!("{} (`{}`)", inviter.tag(), inviter.id));
    let ends_at = found.expires_at.as_deref().and_then(date_in);
    let mut fields = vec![
        field(call, "server", guild.unwrap_or_else(unknown), false),
        field(call, "channel", channel.unwrap_or_else(unknown), true),
        field(call, "creator", inviter.unwrap_or_else(unknown), true),
        field(call, "expires", ending(ends_at, lang), true),
    ];
    if let Some(total) = found.approximate_member_count.filter(|total| *total != 0) {
        let online = found.approximate_presence_count.unwrap_or(0).to_string();
        let total = total.to_string();
        let values = [("total", total.as_str()), ("online", online.as_str())];
        let members = said_with(lang, "inv_members_value", &values);
        fields.push(field(call, "members", members, true));
    }
    fields
}

/// What only the server knows of its invitation, and what Kotbo adds to it.
async fn known_here(call: &CommandCall, guild_id: &str, code: &str) -> Result<Vec<Field>, Failed> {
    let kept = search!(guild_invite::Entity => Code eq code).first(&call.engine.db);
    let (live, kept) = tokio::join!(invitations::of_server(guild_id), kept);
    let live = live.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "invitations du serveur illisibles");
        Vec::new()
    });
    let kept = kept?;

    let mut fields = Vec::new();
    if let Some(live) = live.iter().find(|live| live.code == code) {
        let most = live.max_uses.filter(|most| *most != 0);
        let most = most.map_or_else(|| "∞".to_string(), |most| most.to_string());
        let uses = format!("{} / {most}", live.uses.unwrap_or(0));
        let temporary = yes_or_no(live.temporary, call.lang);
        fields.push(field(call, "uses", uses, true));
        fields.push(field(call, "temporary", temporary, true));
    }
    let Some(kept) = kept else {
        return Ok(fields);
    };
    let role_ids = kept.join_role_ids.unwrap_or_default();
    if !role_ids.is_empty() {
        fields.push(field(call, "roles", mentions_of(&role_ids), false));
    }
    let allowed = kept.allowed_user_ids.map_or(0, |ids| ids.len());
    if allowed > 0 {
        let count = said_with(
            call.lang,
            "inv_allowed_count",
            &[("n", &allowed.to_string())],
        );
        fields.push(field(call, "allowed", count, false));
    }
    Ok(fields)
}

fn field(call: &CommandCall, name: &str, value: String, is_beside: bool) -> Field {
    let name = said(call.lang, &format!("inv_field_{name}"));
    (name, value, is_beside)
}
