//! The rules of a server as Discord has them, and writing ours there.
use std::sync::Arc;

use runique::{aliases::ADb, prelude::tracing, translation::Lang};

use crate::{failed, refused};
use base_discord::{
    rights::permissions::{MANAGE_GUILD, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        automod_rules::{self, Action, NewRule, Rule, Trigger, Watched},
        server::{self, Member, Server},
    },
};
use discord_shared::failures::Failed;
use guild_core::language;
use guild_discord_logs::event_channel::channel_for;
use guild_moderation::bot_texts::said;

/// The event of the journals: Discord publishes it itself, in the channel its rules name.
const EVENT: &str = "automod_native_alert";
/// What Discord takes.
const MOST_ROLES: usize = 20;
const MOST_CHANNELS: usize = 50;

/// What a rule is named on Discord, and what sets it off.
#[derive(Clone, Copy)]
pub struct Named {
    pub name: &'static str,
    pub trigger: Trigger,
}

/// What a rule looks for, and what it does.
pub struct Content {
    pub watched: Watched,
    pub actions: Vec<Action>,
}

pub struct OnDiscord {
    server: Arc<Option<Server>>,
    guild_id: String,
    rules: Vec<Rule>,
    pub lang: Lang,
    /// Where Discord tells of what it stops, when the bot can write there.
    alerts_in: Option<String>,
}

impl OnDiscord {
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Self, Failed> {
        let server = server::read_again(guild_id).await.map_err(refused)?;
        let bot_id = server::bot_id().await.map_err(refused)?;
        let bot = server::member(guild_id, &bot_id).await.map_err(refused)?;
        let (Some(here), Some(bot)) = ((*server).as_ref(), (*bot).as_ref()) else {
            return Err(Failed::Undelivered("règles AutoMod : serveur introuvable"));
        };
        if !here.grants(bot, MANAGE_GUILD) {
            return Err(Failed::Undelivered(
                "règles AutoMod : le bot n'a pas « Gérer le serveur »",
            ));
        }
        let rules = automod_rules::all(guild_id).await.map_err(refused)?;
        let alerts_in = alert_channel(db, here, bot).await?;
        Ok(Self {
            guild_id: guild_id.to_string(),
            rules,
            lang: language::spoken_on(db, guild_id).await,
            alerts_in,
            server,
        })
    }

    pub fn alert(&self) -> Option<Action> {
        let channel_id = self.alerts_in.clone()?;
        Some(Action::Alert { channel_id })
    }

    /// Those of `ids` still on the server: Discord refuses a rule that names another.
    pub fn known_roles(&self, ids: Option<&[String]>) -> Vec<String> {
        let roles = (*self.server).iter().flat_map(|server| &server.roles);
        let known: Vec<&str> = roles.map(|role| role.id.as_str()).collect();
        among(&known, ids, MOST_ROLES)
    }

    /// The same for channels and categories.
    pub fn known_channels(&self, ids: Option<&[String]>) -> Vec<String> {
        let channels = (*self.server).iter().flat_map(|server| &server.channels);
        let known: Vec<&str> = channels.map(|channel| channel.id.as_str()).collect();
        among(&known, ids, MOST_CHANNELS)
    }

    /// Writes the rule over ours, or over the only one a server may have of its kind, and
    /// creates it without any. A failure doesn't stop the others.
    pub async fn put(
        &self,
        named: Named,
        content: Content,
        exempt_roles: Vec<String>,
        exempt_channels: Vec<String>,
    ) {
        let Named { name, trigger } = named;
        let rule = NewRule {
            name: name.to_string(),
            trigger,
            watched: content.watched,
            actions: content.actions,
            enabled: true,
            exempt_roles,
            exempt_channels,
        };
        let guild_id = self.guild_id.as_str();
        let written = match self.to_write_over(named) {
            Some(old) => automod_rules::edit(guild_id, &old.id, &rule, "").await,
            None => automod_rules::create(guild_id, &rule, "").await,
        };
        match written {
            Ok(()) => tracing::info!(guild_id, name, "règle AutoMod écrite sur Discord"),
            Err(error) => {
                tracing::error!(%error, guild_id, name, "règle AutoMod refusée par Discord");
            }
        }
    }

    /// Takes away ours alone, never one the server made.
    pub async fn remove(&self, name: &str) {
        let Some(rule) = self.rules.iter().find(|rule| rule.name == name) else {
            return;
        };
        let guild_id = self.guild_id.as_str();
        let why = said(self.lang, "y2_am_audit_config_changed", &[]);
        match automod_rules::remove(guild_id, &rule.id, &why).await {
            Ok(()) => tracing::info!(guild_id, name, "règle AutoMod retirée de Discord"),
            Err(error) => {
                tracing::error!(%error, guild_id, name, "règle AutoMod non retirée de Discord");
            }
        }
    }

    fn to_write_over(&self, Named { name, trigger }: Named) -> Option<&Rule> {
        let ours = self.rules.iter().find(|rule| rule.name == name);
        ours.or_else(|| {
            // Discord takes several of this kind only.
            let is_alone = trigger != Trigger::Keyword;
            let mut rules = self.rules.iter();
            rules.find(|rule| is_alone && rule.is_set_off_by(trigger))
        })
    }
}

/// Discord refuses the whole rule when the bot can't see its channel or write in it: the
/// rule then does without telling.
async fn alert_channel(db: &ADb, server: &Server, bot: &Member) -> Result<Option<String>, Failed> {
    let guild_id = server.id();
    let chosen = channel_for(db, guild_id, EVENT, None).await;
    let Some(channel_id) = chosen.map_err(failed)? else {
        return Ok(None);
    };
    let takes_messages = server
        .channel(&channel_id)
        .is_some_and(|channel| channel.takes_messages());
    if takes_messages && server.allows(&channel_id, bot, VIEW_CHANNEL | SEND_MESSAGES) {
        return Ok(Some(channel_id));
    }
    tracing::warn!(
        guild_id,
        channel_id,
        "salon d'alerte AutoMod fermé au bot, règles écrites sans alerte"
    );
    Ok(None)
}

fn among(known: &[&str], ids: Option<&[String]>, most: usize) -> Vec<String> {
    let ids = ids.unwrap_or_default().iter();
    ids.filter(|id| known.contains(&id.as_str()))
        .take(most)
        .cloned()
        .collect()
}
