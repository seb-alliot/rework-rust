//! The tools set up in one click: what they need is made when it isn't there.
use runique::prelude::*;

use base_database::{db::create_or_change, server_part::ServerPart};
use base_discord::{
    DiscordError,
    requests::changes::Target,
    rights::{
        permissions::{
            ATTACH_FILES, MANAGE_CHANNELS, MANAGE_MESSAGES, MANAGE_ROLES, READ_MESSAGE_HISTORY,
            SEND_MESSAGES, VIEW_CHANNEL,
        },
        reach::BotReach,
    },
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        role_changes::{self, RoleSettings},
        server::{self, Server, kind},
    },
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use discord_shared::{
    language::{said, said_with},
    sending::calls::Call,
};
use entities_protection::raid_protection_config as raid;
use entities_servers::guild;
use guild_automod::recommended::arm_against_spam;
use guild_channels::management::trap_channel;
use guild_core::save;
use guild_moderation::applied_sanctions::jail::setup::set_up as set_jail_up;
use guild_raid_protection::{settings, shield};
use runique::translation::t;

use super::security::Trap;

const GREY: u32 = 0x95a5a6;

/// Gives what to tell.
pub async fn set_up(call: &Call, guild_id: &str, tool: &str) -> Result<String, Failure> {
    let word = |name: &str| said_with(call.lang, "setup_reason_setup", &[("user", name)]);
    let tools = Tools {
        call,
        guild_id,
        reason: word(&call.user.name),
    };
    match tool {
        "jail" => tools.jail().await,
        "honeypot" => tools.trap().await,
        "shield" => {
            let channel_id = shield::post_panel_again(&call.engine, guild_id).await?;
            Ok(tools.told("shield", &[("channel", &format!("<#{channel_id}>"))]))
        }
        "captcha" => tools.captcha().await,
        "scam" => {
            let settings = raid::ActiveModel {
                vision_enabled: Set(true),
                scam_filter_enabled: Set(true),
                scam_qr_filter_enabled: Set(true),
                ..Default::default()
            };
            tools.write(settings).await?;
            Ok(tools.told("scam", &[]))
        }
        "spam" => {
            arm_against_spam(&call.engine, guild_id).await?;
            Ok(tools.told("spam", &[]))
        }
        _ => Ok(said(call.lang, "setup_action_failed")),
    }
}

struct Tools<'a> {
    call: &'a Call,
    guild_id: &'a str,
    /// Written in the audit log of the server.
    reason: String,
}

impl Tools<'_> {
    fn told(&self, tool: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("setup_sec_{tool}_done"), values)
    }

    /// The server as it is now: a channel or a role may have just been removed.
    async fn server(&self) -> Result<Server, Failure> {
        let server = server::ask_server(self.guild_id).await?;
        server.ok_or(Failure::Discord(DiscordError::Refused(404)))
    }

    async fn write(&self, changes: raid::ActiveModel) -> Result<(), Failure> {
        let changes = raid::ActiveModel {
            guild_id: Set(self.guild_id.to_owned()),
            ..changes
        };
        create_or_change(&self.call.engine.db, changes, &[raid::Column::GuildId]).await?;
        forget_server_at_once(&self.call.engine, self.guild_id).await;
        Ok(())
    }

    async fn jail(&self) -> Result<String, Failure> {
        if !BotReach::on(self.guild_id)
            .await?
            .has(MANAGE_ROLES | MANAGE_CHANNELS)
        {
            return Err(Failure::wrong_saying(&t("api.jail_bot_rights_missing")));
        }
        let engine = &self.call.engine;
        let jail = set_jail_up(&engine.db, self.guild_id, true).await?;
        forget_server_at_once(engine, self.guild_id).await;
        let values = [
            ("role", &*format!("<@&{}>", jail.role_id)),
            ("count", &jail.channels_updated.to_string()),
        ];
        Ok(self.told("jail", &values))
    }

    async fn trap(&self) -> Result<String, Failure> {
        let (engine, lang) = (&self.call.engine, self.call.lang);
        let (server, trap) = (
            self.server().await?,
            Trap::of_server(&engine.db, self.guild_id).await?,
        );
        let known = trap.and_then(|trap| trap.honeypot_channel_id);
        let channel_id = match known.filter(|id| server.channel(id).is_some()) {
            Some(channel_id) => channel_id,
            None => {
                let bot_id = server::bot_id().await?;
                let rule = NewRule::new(Target::Member(&bot_id), VIEW_CHANNEL | SEND_MESSAGES, 0);
                let name = said(lang, "setup_template_channel_honeypot");
                let db = &engine.db;
                let reason = &self.reason;
                trap_channel::make(db, self.guild_id, lang, name, rule, reason)
                    .await?
                    .id
            }
        };
        let told = self.told("honeypot", &[("channel", &format!("<#{channel_id}>"))]);
        let changes = guild::ActiveModel {
            honeypot_enabled: Set(true),
            honeypot_channel_id: Set(Some(channel_id)),
            ..Default::default()
        };
        save(&engine.db, self.guild_id, changes).await?;
        forget_server_at_once(engine, self.guild_id).await;
        Ok(told)
    }

    async fn captcha(&self) -> Result<String, Failure> {
        let server = self.server().await?;
        let known = settings::of_server(&self.call.engine.db, self.guild_id).await?;
        let has_role = |id: &String| server.roles.iter().any(|role| role.id == *id);
        let role_id = match known.captcha_unverified_role_id.filter(has_role) {
            Some(role_id) => role_id,
            None => self.role_of_newcomers().await?,
        };
        let is_there = |id: &String| server.channel(id).is_some();
        let channel_id = match known.captcha_channel_id.filter(is_there) {
            Some(channel_id) => channel_id,
            None => self.captcha_channel(&role_id).await?,
        };
        let values = [
            ("channel", &*format!("<#{channel_id}>")),
            ("role", &format!("<@&{role_id}>")),
        ];
        let told = self.told("captcha", &values);
        self.write(raid::ActiveModel {
            captcha_enabled: Set(true),
            captcha_channel_id: Set(Some(channel_id)),
            captcha_unverified_role_id: Set(Some(role_id)),
            captcha_trigger: Set("SMART".to_owned()),
            captcha_use_server_icon: Set(true),
            ..Default::default()
        })
        .await?;
        Ok(told)
    }

    async fn role_of_newcomers(&self) -> Result<String, DiscordError> {
        let settings = RoleSettings {
            name: Some(said(self.call.lang, "setup_captcha_role_name")),
            color: Some(GREY),
            permissions: Some(0),
            ..RoleSettings::default()
        };
        role_changes::create(self.guild_id, &settings, &self.reason).await
    }

    /// Seen by the newcomers only.
    async fn captcha_channel(&self, role_id: &str) -> Result<String, DiscordError> {
        let bot_id = server::bot_id().await?;
        let talk = VIEW_CHANNEL | SEND_MESSAGES;
        let settings = ChannelSettings {
            name: Some(said(self.call.lang, "setup_captcha_channel_name")),
            kind: Some(kind::TEXT),
            rules: Some(vec![
                NewRule::new(Target::Role(self.guild_id), 0, VIEW_CHANNEL),
                NewRule::new(Target::Role(role_id), talk | READ_MESSAGE_HISTORY, 0),
                NewRule::new(
                    Target::Member(&bot_id),
                    talk | ATTACH_FILES | MANAGE_MESSAGES,
                    0,
                ),
            ]),
            ..ChannelSettings::default()
        };
        let made = channel_changes::create(self.guild_id, &settings, &self.reason).await?;
        Ok(made.id)
    }
}
