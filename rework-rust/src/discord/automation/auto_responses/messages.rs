//! A message, tried on each rule of its server, the oldest first: the first one that
//! matches it, and lets its author and its channel through, is the only one followed.
use runique::{prelude::*, translation::Lang};
use twilight_model::gateway::{event::Event, payload::incoming::MessageCreate};

use super::{actions, tickets};
use base_discord::{requests::messages, server_content::server};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
    server::server_settings::ServerSettings,
};
use guild_core::language;
use guild_workflows::answering::{
    cooldowns,
    delivery::{self, Asked},
    response::{Answer, Names},
    roles,
    rules::{self, Rule, RuleSettings, Text},
};

/// A message a rule answers, with what its actions need to know.
pub struct Triggered<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub server_name: String,
    pub settings: Option<ServerSettings>,
    pub lang: Lang,
    pub message: &'a MessageCreate,
    pub message_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub role_ids: Vec<String>,
    /// What the bot writes in the journal of Discord for what it does.
    pub reason: String,
    /// What a private message says of where it comes from.
    pub sent_from: String,
}

impl Triggered<'_> {
    /// The name of the author on the server.
    pub fn shown_name(&self) -> &str {
        let author = &self.message.author;
        let member = self.message.member.as_ref();
        let nick = member.and_then(|member| member.nick.as_deref());
        nick.or(author.global_name.as_deref())
            .unwrap_or(&author.name)
    }
}

pub async fn answer(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let rules = rules::on_messages(&heard.engine, guild_id).await?;
    if rules.is_empty() {
        return Ok(());
    }
    let text = Text::new(message.content.trim());
    let channel_id = message.channel_id.to_string();
    let user_id = message.author.id.to_string();
    let roles = message.member.iter().flat_map(|member| &member.roles);
    let role_ids: Vec<String> = roles.map(ToString::to_string).collect();

    let is_followed = |rule: &&Rule| {
        rule.matches(&text)
            && lets_through(&rule.settings, &channel_id, &role_ids)
            && cooldowns::claim(&rule.settings, &channel_id, &user_id)
    };
    let Some(rule) = rules.iter().find(is_followed) else {
        return Ok(());
    };

    let (server, settings) = tokio::join!(
        server::server(guild_id),
        ServerSettings::read(&heard.engine, guild_id),
    );
    let settings = settings?;
    let server_name = match server.as_deref() {
        Ok(Some(server)) => server.name.clone(),
        _ => String::new(),
    };
    let chosen = settings.as_ref().and_then(|row| row.language.as_deref());
    let lang = language::spoken(guild_id, chosen).await;
    let unnamed = said(lang, "y3_patch_server_fallback");
    let shown = if server_name.is_empty() {
        &unnamed
    } else {
        &server_name
    };
    let from = [("server", shown.as_str())];
    let sent_from = said_with(lang, "y3_patch_sent_from", &from);
    let triggered = Triggered {
        engine: &heard.engine,
        guild_id,
        server_name,
        settings,
        lang,
        message,
        message_id: message.id.to_string(),
        channel_id,
        user_id,
        role_ids,
        reason: said(lang, "x4_autoresponse_audit_trigger"),
        sent_from,
    };
    follow(&triggered, &rule.settings).await;
    rules::count_use(&heard.engine.db, &rule.settings.id).await;
    Ok(())
}

/// Whether the rule is for this channel and for who has these roles.
fn lets_through(rule: &RuleSettings, channel_id: &str, role_ids: &[String]) -> bool {
    let is_here = |ids: &[String]| ids.iter().any(|id| id == channel_id);
    let has_one = |ids: &[String]| ids.iter().any(|id| role_ids.contains(id));
    let allowed_channels = listed(&rule.allowed_channel_ids);
    let allowed_roles = listed(&rule.allowed_role_ids);
    !is_here(listed(&rule.banned_channel_ids))
        && (allowed_channels.is_empty() || is_here(allowed_channels))
        && !has_one(listed(&rule.banned_role_ids))
        && (allowed_roles.is_empty() || has_one(allowed_roles))
}

fn listed(ids: &Option<Vec<String>>) -> &[String] {
    ids.as_deref().unwrap_or_default()
}

/// Does all the rule asks, in order: what fails is logged, and the rest goes on.
async fn follow(triggered: &Triggered<'_>, rule: &RuleSettings) {
    let Triggered {
        engine,
        guild_id,
        user_id,
        channel_id,
        message_id,
        ..
    } = triggered;
    roles::change(guild_id, user_id, rule).await;

    if rule.delete_trigger {
        if let Err(error) = messages::remove(channel_id, message_id, "").await {
            tracing::warn!(%error, guild_id, rule = %rule.id, "message déclencheur non supprimé");
        }
    } else {
        for emoji in listed(&rule.reactions) {
            if let Err(refusal) = messages::react(channel_id, message_id, emoji).await {
                tracing::warn!(%refusal, guild_id, rule = %rule.id, "réaction automatique refusée");
            }
        }
    }

    actions::run(triggered, rule).await;

    let names = Names {
        user_id,
        shown: triggered.shown_name(),
        username: &triggered.message.author.name,
        server: &triggered.server_name,
        channel_id: Some(channel_id),
    };
    if let Some(answer) = Answer::drawn(rule.response.as_deref(), &names) {
        let asked = Asked {
            guild_id,
            user_id,
            channel_id: Some(channel_id),
            message_id: (!rule.delete_trigger).then_some(message_id.as_str()),
            sent_from: &triggered.sent_from,
        };
        delivery::send(&engine.db, rule, &answer, &asked).await;
    }

    if rule.close_ticket
        && let Err(error) = tickets::close(triggered).await
    {
        tracing::error!(%error, guild_id, rule = %rule.id, "ticket non fermé par une réponse automatique");
    }
}
