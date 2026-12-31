//! Setting the quarantine of a server up: its role, the channel kept for it, and every
//! other channel hidden from it.
use runique::{prelude::*, translation::Lang};

use super::settings_of;
use base_database::db::{create_or_change, now};
use base_discord::{
    DiscordError,
    requests::changes::Target,
    rights::permissions::{MANAGE_MESSAGES, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::{self, NewRule, RuleChange},
        role_changes::{self, RoleSettings},
        server::{self, Channel, Server},
    },
};
use base_web::response::Failure;
use entities_protection::raid_protection_config as settings;
use guild_core::language;

const ROLE_NAME: &str = "Jail";
const ROLE_COLOR: u32 = 0x4b5563;
/// What the members in quarantine keep in their own channel.
const IN_ITS_CHANNEL: u128 = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetUp {
    pub role_id: String,
    pub channel_id: Option<String>,
    pub channels_updated: usize,
}

/// Makes what is missing and hides the channels that aren't: asked for again, it
/// repairs those that lost their rule.
pub async fn set_up(db: &ADb, guild_id: &str, with_channel: bool) -> Result<SetUp, Failure> {
    let lang = language::spoken_on(db, guild_id).await;
    let saved = settings_of(db, guild_id).await?;
    let unknown = || Failure::Discord(DiscordError::Refused(404));
    let known = server::ask_server(guild_id).await?.ok_or_else(unknown)?;

    let has_role = |id: &String| known.roles.iter().any(|role| role.id == *id);
    let role_id = match saved.role_id.filter(has_role) {
        Some(role_id) => role_id,
        None => make_role(guild_id, lang).await?,
    };
    let is_there = |id: &String| known.channel(id).is_some();
    let mut channel_id = saved.channel_id.filter(is_there);
    if channel_id.is_none() && with_channel {
        channel_id = Some(make_channel(guild_id, &role_id, lang).await?);
    }

    let mut channels_updated = 0;
    for channel in known.channels.iter().filter(|channel| !channel.is_thread()) {
        let is_its_own = channel_id.as_deref() == Some(channel.id.as_str());
        if !is_its_own && known.follows_category(channel) {
            continue;
        }
        match rule_on(channel, &role_id, is_its_own, lang).await {
            Ok(()) => channels_updated += 1,
            Err(error) => {
                tracing::debug!(%error, guild_id, channel = channel.id, "salon non fermé à la quarantaine");
            }
        }
    }
    // The channel just made isn't in the server read before it.
    if channel_id
        .as_ref()
        .is_some_and(|id| known.channel(id).is_none())
    {
        channels_updated += 1;
    }

    let row = settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        jail_role_id: Set(Some(role_id.clone())),
        jail_channel_id: Set(channel_id.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    create_or_change(db, row, &[settings::Column::GuildId]).await?;
    Ok(SetUp {
        role_id,
        channel_id,
        channels_updated,
    })
}

/// Hides a channel just made from the quarantine, or opens the one kept for it.
pub async fn close_new(db: &ADb, guild_id: &str, channel_id: &str) -> Result<(), Failure> {
    let saved = settings_of(db, guild_id).await?;
    let Some(role_id) = saved.role_id else {
        return Ok(());
    };
    // The channel is missing from what was kept before it.
    let known = server::read_again(guild_id).await?;
    let found = (*known).as_ref();
    let Some((known, channel)) = found.and_then(|known| Some((known, known.channel(channel_id)?)))
    else {
        return Ok(());
    };
    let is_its_own = saved.channel_id.as_deref() == Some(channel_id);
    // Opened to the quarantine as it was made: it is the one being set up.
    let is_open_to_it = channel.rule_of(&role_id).0 & VIEW_CHANNEL != 0;
    if known.follows_category(channel) || is_open_to_it {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    rule_on(channel, &role_id, is_its_own, lang).await?;
    Ok(())
}

async fn make_role(guild_id: &str, lang: Lang) -> Result<String, DiscordError> {
    let role = RoleSettings {
        name: Some(ROLE_NAME.to_string()),
        color: Some(ROLE_COLOR),
        permissions: Some(0),
        hoist: Some(false),
        mentionable: Some(false),
        ..RoleSettings::default()
    };
    role_changes::create(guild_id, &role, &lang.get("bot.x7_jail_reason_role")).await
}

async fn make_channel(guild_id: &str, role_id: &str, lang: Lang) -> Result<String, DiscordError> {
    let bot_id = server::bot_id().await?;
    let channel = ChannelSettings {
        name: Some(lang.get("bot.x7_jail_channel_name").into_owned()),
        kind: Some(server::kind::TEXT),
        topic: Some(lang.get("bot.x7_jail_channel_topic").into_owned()),
        rules: Some(vec![
            NewRule::new(Target::Role(guild_id), 0, VIEW_CHANNEL),
            NewRule::new(Target::Role(role_id), IN_ITS_CHANNEL, 0),
            NewRule::new(Target::Member(&bot_id), IN_ITS_CHANNEL | MANAGE_MESSAGES, 0),
        ]),
        ..ChannelSettings::default()
    };
    let why = lang.get("bot.x7_jail_reason_channel");
    Ok(channel_changes::create(guild_id, &channel, &why).await?.id)
}

/// Hides the channel from the quarantine, or opens the one kept for it.
async fn rule_on(
    channel: &Channel,
    role_id: &str,
    is_its_own: bool,
    lang: Lang,
) -> Result<(), DiscordError> {
    let now = channel.rule_of(role_id);
    let (change, why) = if is_its_own {
        let opened = RuleChange {
            allow: IN_ITS_CHANNEL,
            ..RuleChange::default()
        };
        (opened, "bot.x7_jail_reason_jail_channel")
    } else {
        if now.1 & VIEW_CHANNEL != 0 {
            return Ok(());
        }
        let hidden = RuleChange {
            deny: VIEW_CHANNEL,
            ..RuleChange::default()
        };
        (hidden, "bot.x7_jail_reason_channel_hidden")
    };
    channel_rules::change(
        &channel.id,
        Target::Role(role_id),
        now,
        change,
        &lang.get(why),
    )
    .await
}

/// The channel kept for the quarantine must stay open to it, or the member sees nothing
/// left at all.
pub(super) async fn open_own_channel(
    guild_id: &str,
    role_id: &str,
    channel_id: Option<&str>,
    lang: Lang,
) {
    let Some(channel_id) = channel_id else {
        return;
    };
    let Ok(known) = server::server(guild_id).await else {
        return;
    };
    let known: Option<&Server> = (*known).as_ref();
    let Some((known, channel)) = known.and_then(|known| Some((known, known.channel(channel_id)?)))
    else {
        return;
    };
    if is_seen_by(known, channel, role_id) {
        return;
    }
    if let Err(error) = rule_on(channel, role_id, true, lang).await {
        tracing::warn!(%error, guild_id, channel_id, "salon de quarantaine fermé à son rôle");
    }
}

/// Whether who has this role alone sees the channel.
fn is_seen_by(known: &Server, channel: &Channel, role_id: &str) -> bool {
    let (allow, deny) = channel.rule_of(role_id);
    if (allow | deny) & VIEW_CHANNEL != 0 {
        return allow & VIEW_CHANNEL != 0;
    }
    known.is_open(channel)
}
