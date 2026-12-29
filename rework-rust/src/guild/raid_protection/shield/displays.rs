//! Where the level shows on Discord: a panel the team changes it from, in a channel of
//! theirs, and the name of a voice channel nobody joins.
// Bot: shieldService.ts, `postShieldPanel`, `createShieldPanelChannel`,
// `createShieldStatusChannel`, `refreshShieldDisplays`.
use std::time::Duration;

use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::levels::{self, Level};
use crate::settings::of_server;
use base_discord::{
    DiscordError,
    requests::{
        changes::Target,
        messages::{
            self, Embed, Message,
            components::{Button, Component, Style},
        },
    },
    rights::permissions::{CONNECT, EMBED_LINKS, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels, server,
    },
};
use base_web::response::Failure;
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_core::language;
use guild_moderation::bot_texts::said;

/// Discord lets a channel be renamed twice in ten minutes: beyond, the name stays late.
const LONGEST_RENAMING: Duration = Duration::from_secs(5);

/// Posts the panel in a channel the server doesn't see, and removes the one before: two
/// panels would contradict each other.
pub(super) async fn post_panel(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
) -> Result<Model, Failure> {
    let lang = language::spoken_on(db, guild_id).await;
    let refused = |why: &str| {
        let why = said(lang, &format!("x8_shield_post_{why}"), &[]);
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    };
    let Some(channel) = channels::to_write_in(guild_id, channel_id).await? else {
        return Err(refused("no_channel"));
    };
    // As it is now: the channel may have just been made, or hidden.
    let server = server::ask_server(guild_id).await?;
    let around = server.as_ref().and_then(|server| {
        let parent = channel.parent_id.as_deref().filter(|_| channel.is_thread());
        server.channel(parent.unwrap_or(&channel.id))
    });
    let is_hidden = server
        .as_ref()
        .zip(around)
        .is_some_and(|(server, around)| !server.is_open(around));
    if !is_hidden {
        return Err(refused("public_channel"));
    }

    let before = of_server(db, guild_id).await?;
    let posted = messages::post(&channel.id, &panel(Level::of(&before), lang)).await;
    let message_id = posted.map_err(|error| match error {
        DiscordError::Refused(_) => refused("cannot_write"),
        error => error.into(),
    })?;
    let old = before
        .shield_panel_channel_id
        .clone()
        .zip(before.shield_panel_message_id.clone());
    let saved = ActiveModel {
        shield_panel_channel_id: Set(Some(channel.id)),
        shield_panel_message_id: Set(Some(message_id)),
        ..before.into()
    };
    let saved = saved.update(db).await?;
    if let Some((channel_id, message_id)) = old
        && let Err(error) = messages::remove(&channel_id, &message_id, "").await
    {
        tracing::warn!(%error, guild_id, "ancien panneau Shield non retiré");
    }
    Ok(saved)
}

fn panel(level: Level, lang: Lang) -> Message {
    let legend = levels::ALL.map(|known| {
        let here = if known == level { " ◀" } else { "" };
        format!(
            "{} **Shield {}** · {}{here}\n{}",
            known.emoji(),
            known.number(),
            known.name(lang),
            known.summary(lang),
        )
    });
    let number = level.number().to_string();
    let title = [
        ("emoji", level.emoji()),
        ("level", number.as_str()),
        ("name", &level.name(lang)),
    ];
    let legend = legend.join("\n\n");
    let embed = Embed {
        title: said(lang, "x8_shield_panel_title", &title),
        color: level.color(),
        description: Some(said(lang, "x8_shield_panel_desc", &[("legend", &legend)])),
        footer: Some(said(lang, "x8_shield_panel_footer", &[])),
        ..Embed::default()
    };
    // The bot answers them.
    let buttons = levels::ALL.map(|known| {
        let number = known.number();
        let style = match number {
            _ if known == level => Style::Primary,
            1 | 2 => Style::Danger,
            _ => Style::Secondary,
        };
        Button::new(style, format!("shield:set:{number}"), number.to_string())
            .with_emoji(known.emoji())
            .disabled(known == level)
    });
    Message::embed(embed).with_components(vec![Component::buttons(buttons.into())])
}

/// Makes a channel only the bot and the administrators see, for the team to be let in;
/// gives its identifier.
pub(super) async fn create_panel_channel(db: &ADb, guild_id: &str) -> Result<String, Failure> {
    let lang = language::spoken_on(db, guild_id).await;
    let bot_id = server::bot_id().await?;
    let own = VIEW_CHANNEL | SEND_MESSAGES | EMBED_LINKS;
    let wanted = ChannelSettings {
        name: Some("shield".to_string()),
        kind: Some(server::kind::TEXT),
        topic: Some(said(lang, "x8_shield_panel_channel_topic", &[])),
        rules: Some(vec![
            // The role everybody has carries the identifier of the server.
            NewRule::new(Target::Role(guild_id), 0, VIEW_CHANNEL),
            NewRule::new(Target::Member(&bot_id), own, 0),
        ]),
        ..ChannelSettings::default()
    };
    let reason = said(lang, "x8_shield_panel_channel_reason", &[]);
    Ok(channel_changes::create(guild_id, &wanted, &reason)
        .await?
        .id)
}

/// Makes the voice channel named after the level, beside the panel and seen by the same
/// people.
pub(super) async fn create_status_channel(
    db: &ADb,
    guild_id: &str,
) -> Result<(String, Model), Failure> {
    let settings = of_server(db, guild_id).await?;
    let lang = language::spoken_on(db, guild_id).await;
    let panel = match settings.shield_panel_channel_id.as_deref() {
        Some(panel_id) if channels::is_of_server(panel_id, guild_id).await? => {
            Some(channel_changes::settings_of(panel_id).await?)
        }
        _ => None,
    };
    let (parent_id, rules) = panel.map_or((None, Vec::new()), |panel| {
        (panel.parent_id, panel.rules.unwrap_or_default())
    });
    let (of_everyone, mut rules): (Vec<_>, Vec<_>) = rules
        .into_iter()
        .partition(|rule| rule.target_id() == guild_id);
    let hidden = if of_everyone.is_empty() {
        0
    } else {
        VIEW_CHANNEL
    };
    rules.push(NewRule::new(Target::Role(guild_id), 0, CONNECT | hidden));
    let wanted = ChannelSettings {
        name: Some(status_name(Level::of(&settings))),
        kind: Some(server::kind::VOICE),
        parent_id,
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    let reason = said(lang, "x8_shield_status_channel_reason", &[]);
    let made = channel_changes::create(guild_id, &wanted, &reason).await?;
    let saved = ActiveModel {
        shield_status_channel_id: Set(Some(made.id.clone())),
        ..settings.into()
    };
    Ok((made.id, saved.update(db).await?))
}

fn status_name(level: Level) -> String {
    format!("{} Shield {}", level.emoji(), level.number())
}

/// Brings the panel and the channel to the level of `settings`. The panel is the
/// reference: the name of the channel follows when Discord lets it.
pub(super) async fn refresh(settings: Model, lang: Lang) {
    let guild_id = settings.guild_id.as_str();
    let level = Level::of(&settings);
    if let (Some(channel_id), Some(message_id)) = (
        &settings.shield_panel_channel_id,
        &settings.shield_panel_message_id,
    ) && let Err(error) = messages::edit(channel_id, message_id, &panel(level, lang)).await
    {
        tracing::warn!(%error, guild_id, "panneau Shield non mis à jour");
    }
    let Some(channel_id) = &settings.shield_status_channel_id else {
        return;
    };
    let renamed = async {
        let name = status_name(level);
        match channels::read(channel_id).await? {
            Some(channel) if channel.name != name => {
                channels::rename(channel_id, &name, "Shield").await
            }
            _ => Ok(()),
        }
    };
    match tokio::time::timeout(LONGEST_RENAMING, renamed).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, guild_id, "salon de statut Shield non renommé"),
        Err(_) => tracing::debug!(guild_id, "salon de statut Shield renommé trop souvent"),
    }
}
