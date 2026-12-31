//! What protects the server: the rights the bot misses, and the state of each tool.
use runique::{prelude::*, sea_orm::DerivePartialModel, translation::Lang};

use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::components::{Button, Component, Style},
    rights::{
        permissions::{
            BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES, MANAGE_ROLES,
            MODERATE_MEMBERS, VIEW_AUDIT_LOG,
        },
        reach::top_role,
    },
    server_content::server,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::Call,
};
use entities_servers::guild;
use guild_automod::filters;
use guild_raid_protection::settings;

const NEEDED: [(u128, &str); 7] = [
    (MANAGE_ROLES, "manage_roles"),
    (MANAGE_CHANNELS, "manage_channels"),
    (MANAGE_MESSAGES, "manage_messages"),
    (MODERATE_MEMBERS, "moderate"),
    (KICK_MEMBERS, "kick"),
    (BAN_MEMBERS, "ban"),
    (VIEW_AUDIT_LOG, "audit"),
];

/// The tools, by row of buttons.
const TOOLS: [[(&str, &str); 3]; 2] = [
    [("jail", "🔒"), ("honeypot", "🍯"), ("shield", "🛡️")],
    [("captcha", "🔐"), ("scam", "🔍"), ("spam", "🐢")],
];

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Trap {
    honeypot_enabled: bool,
    pub honeypot_channel_id: Option<String>,
}

pub fn tools(lang: Lang) -> impl Iterator<Item = Component> {
    TOOLS.into_iter().map(move |row| {
        let buttons = row.map(|(tool, emoji)| {
            let label = said(lang, &format!("setup_tool_{tool}"));
            Button::new(Style::Secondary, format!("setup:sec:{tool}"), label).with_emoji(emoji)
        });
        Component::buttons(buttons.into())
    })
}

pub async fn state(call: &Call, guild_id: &str) -> Result<Vec<String>, Failed> {
    let (lang, db) = (call.lang, &call.engine.db);
    let (trap, raid, filters) = tokio::try_join!(
        Trap::of_server(db, guild_id),
        settings::of_server(db, guild_id),
        filters::of_server(db, guild_id),
    )?;
    let filled = |id: Option<String>| id.filter(|id| !id.is_empty());
    let trap = trap.filter(|trap| trap.honeypot_enabled);
    let trap = trap.and_then(|trap| filled(trap.honeypot_channel_id));
    let has_captcha = raid.captcha_enabled && raid.captcha_unverified_role_id.is_some();
    let captcha = filled(raid.captcha_channel_id).filter(|_| has_captcha);
    let in_channel = |id: Option<String>| id.map(|id| format!("<#{id}>"));
    let on_or_off = |is_on: bool| is_on.then(String::new);

    // What each tool uses, `None` when it is off.
    let tools = [
        (
            "jail",
            filled(raid.jail_role_id).map(|id| format!("<@&{id}>")),
        ),
        ("honeypot", in_channel(trap)),
        ("shield", in_channel(filled(raid.shield_panel_channel_id))),
        ("captcha", in_channel(captcha)),
        (
            "scam",
            on_or_off(raid.vision_enabled && raid.scam_filter_enabled),
        ),
        ("spam", on_or_off(filters.spam_enabled)),
    ];
    let mut lines = vec![
        format!("**{}**", said(lang, "setup_diag_title")),
        diagnosis(lang, guild_id).await?,
        String::new(),
        format!("**{}**", said(lang, "setup_tools_title")),
    ];
    lines.extend(tools.into_iter().map(|(tool, used)| {
        let name = said(lang, &format!("setup_tool_{tool}"));
        match used {
            Some(used) if used.is_empty() => format!("🟢 {name}"),
            Some(used) => format!("🟢 {name} : {used}"),
            None => format!("⚪ {name} : {}", said(lang, "setup_tool_off")),
        }
    }));
    Ok(lines)
}

async fn diagnosis(lang: Lang, guild_id: &str) -> Result<String, Failed> {
    let bot_id = server::bot_id().await?;
    let (server, bot) =
        tokio::try_join!(server::server(guild_id), server::member(guild_id, &bot_id))?;
    let (Some(server), Some(bot)) = (&*server, &*bot) else {
        return Err(Failed::Undelivered("bot absent du serveur"));
    };
    let missing: Vec<String> = NEEDED
        .into_iter()
        .filter(|(right, _)| !server.grants(bot, *right))
        .map(|(_, name)| said(lang, &format!("setup_perm_{name}")))
        .collect();
    if !missing.is_empty() {
        let missing = missing.join(", ");
        return Ok(said_with(
            lang,
            "setup_diag_missing",
            &[("perms", &missing)],
        ));
    }
    let position = top_role(server, bot).map_or(0, |role| role.position);
    let others = server.roles.len().saturating_sub(1);
    let values = [
        ("position", &*position.to_string()),
        ("total", &others.to_string()),
    ];
    Ok(said_with(lang, "setup_diag_ok", &values))
}
