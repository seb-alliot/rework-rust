//! What a rule does beside its answer, written as JSON on the dashboard or by the MCP: a
//! private message, a time-out, an alert, XP, channels, roles, a thread.
use std::fmt::Display;

use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{self, Value},
        tracing,
    },
};

use super::{messages::Triggered, role_colors, threads};
use base_database::db::now;
use base_discord::{
    members::sanctions,
    requests::messages::{self, Mentions, Message},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channels,
        role_changes::{self, RoleSettings},
        server::kind,
    },
};
use base_writing::sent_values::is_truthy;
use discord_shared::server::progression::{self, Place};
use guild_progression::levels::xp::{self, Given, HIGHEST_XP};
use guild_workflows::answering::rules::RuleSettings;

/// Runs them one after the other; what fails is logged, and the next ones go on.
pub async fn run(triggered: &Triggered<'_>, rule: &RuleSettings) {
    let read: Value;
    let asked = match &rule.actions {
        None => return,
        // Some were saved as the text of their JSON.
        Some(Value::String(text)) => match serde_json::from_str(text) {
            Ok(asked) => {
                read = asked;
                &read
            }
            Err(error) => {
                tracing::warn!(%error, rule = %rule.id, "actions d'une réponse automatique illisibles");
                return;
            }
        },
        Some(asked) => asked,
    };
    let actions = Actions {
        triggered,
        rule_id: &rule.id,
        asked,
    };
    actions.write_to_the_member().await;
    actions.time_out().await;
    actions.alert_the_staff().await;
    actions.change_xp().await;
    actions.create_channel().await;
    actions.remove_channel().await;
    actions.create_role().await;
    actions.remove_role().await;
    if let Some(thread) = asked.get("createThread").filter(|asked| is_truthy(asked))
        && !rule.delete_trigger
    {
        actions.log("fil", threads::open(triggered, thread).await);
    }
}

struct Actions<'a> {
    triggered: &'a Triggered<'a>,
    rule_id: &'a str,
    asked: &'a Value,
}

/// The text `name` of `asked`, unless it is empty.
fn text<'a>(asked: &'a Value, name: &str) -> Option<&'a str> {
    let text = asked.get(name)?.as_str()?;
    Some(text).filter(|text| !text.is_empty())
}

impl Actions<'_> {
    fn log<T, E: Display>(&self, what: &str, done: Result<T, E>) {
        if let Err(error) = done {
            let guild_id = self.triggered.guild_id;
            tracing::warn!(%error, guild_id, rule = self.rule_id, what, "action automatique non faite");
        }
    }

    async fn write_to_the_member(&self) {
        let Some(said) = text(self.asked, "sendDm") else {
            return;
        };
        let message = Message::text(said).notifying(Mentions::AsWritten);
        let Triggered {
            user_id, sent_from, ..
        } = self.triggered;
        self.log(
            "message privé",
            messages::tell(user_id, message, sent_from).await,
        );
    }

    async fn time_out(&self) {
        let seconds = self.asked.get("timeoutSeconds").and_then(Value::as_f64);
        let Some(seconds) = seconds.filter(|seconds| *seconds > 0.0) else {
            return;
        };
        let length = TimeDelta::try_milliseconds((seconds * 1000.0) as i64);
        let Some(until) = length.and_then(|length| now().checked_add_signed(length)) else {
            return;
        };
        let Triggered {
            guild_id,
            user_id,
            reason,
            ..
        } = self.triggered;
        let done = sanctions::time_out(guild_id, user_id, Some(until), reason).await;
        self.log("exclusion temporaire", done);
    }

    async fn alert_the_staff(&self) {
        let channel_id = text(self.asked, "staffAlertChannelId");
        let said = text(self.asked, "staffAlertMessage");
        let (Some(channel_id), Some(said)) = (channel_id, said) else {
            return;
        };
        if self.is_ours(channel_id).await {
            let message = Message::text(said).notifying(Mentions::AsWritten);
            self.log("alerte", messages::post(channel_id, &message).await);
        }
    }

    /// Whether the channel is of this server: the rule may name any.
    async fn is_ours(&self, channel_id: &str) -> bool {
        match channels::is_of_server(channel_id, self.triggered.guild_id).await {
            Ok(is_ours) => is_ours,
            Err(error) => {
                self.log("salon", Err::<(), _>(error));
                false
            }
        }
    }

    /// Gives XP, or takes some for a negative amount.
    async fn change_xp(&self) {
        let amount = self.asked.get("addXp").and_then(Value::as_f64);
        let amount = amount.map_or(0, |amount| amount as i64);
        let amount = amount.clamp(-HIGHEST_XP, HIGHEST_XP);
        let Triggered {
            engine,
            guild_id,
            user_id,
            channel_id,
            ..
        } = self.triggered;
        if amount < 0 {
            self.log("XP", xp::take(engine, guild_id, user_id, -amount).await);
        } else if amount > 0 && !self.gains_nothing().await {
            let given = Given {
                channel_id: Some(channel_id),
                ..Given::default()
            };
            let done = xp::give(engine, guild_id, user_id, amount, given).await;
            self.log("XP", done);
        }
    }

    /// Whether the server keeps the member, or this channel, out of all progression.
    async fn gains_nothing(&self) -> bool {
        let Triggered {
            settings,
            user_id,
            role_ids,
            channel_id,
            ..
        } = self.triggered;
        let Some(settings) = settings else {
            return false;
        };
        let kept_out = settings.progression_blacklist_channel_ids.as_deref();
        let channel = if kept_out.is_none_or(<[String]>::is_empty) {
            None
        } else {
            channels::read(channel_id).await.unwrap_or_else(|error| {
                self.log("salon", Err::<(), _>(error));
                None
            })
        };
        let place = Place {
            channel_id,
            parent_id: channel
                .as_ref()
                .and_then(|found| found.parent_id.as_deref()),
            is_thread: channel.as_ref().is_some_and(|found| found.is_thread()),
        };
        progression::is_kept_out(settings, user_id, role_ids, Some(place)).await
    }

    async fn create_channel(&self) {
        let Some(asked) = self.asked.get("createChannel") else {
            return;
        };
        let Some(name) = text(asked, "name") else {
            return;
        };
        let settings = ChannelSettings {
            name: Some(name.to_string()),
            kind: Some(match text(asked, "type") {
                Some("voice") => kind::VOICE,
                Some("category") => kind::CATEGORY,
                _ => kind::TEXT,
            }),
            parent_id: text(asked, "categoryId").map(str::to_string),
            ..ChannelSettings::default()
        };
        let created = channel_changes::create_or_why(self.triggered.guild_id, &settings, "").await;
        self.log("création de salon", created);
    }

    async fn remove_channel(&self) {
        let Some(channel_id) = text(self.asked, "deleteChannelId") else {
            return;
        };
        if self.is_ours(channel_id).await {
            let removed = channel_changes::remove(channel_id, &self.triggered.reason).await;
            self.log("suppression de salon", removed);
        }
    }

    async fn create_role(&self) {
        let Some(asked) = self.asked.get("createRole") else {
            return;
        };
        let Some(name) = text(asked, "name") else {
            return;
        };
        let Ok(color) = role_colors::read(asked.get("color")) else {
            self.log("création de rôle", Err::<(), _>("couleur illisible"));
            return;
        };
        let settings = RoleSettings {
            name: Some(name.to_string()),
            color,
            ..RoleSettings::default()
        };
        let Triggered {
            guild_id, reason, ..
        } = self.triggered;
        let created = role_changes::create(guild_id, &settings, reason).await;
        self.log("création de rôle", created);
    }

    async fn remove_role(&self) {
        let Some(role_id) = text(self.asked, "deleteRoleId") else {
            return;
        };
        let Triggered {
            guild_id, reason, ..
        } = self.triggered;
        let removed = role_changes::remove(guild_id, role_id, reason).await;
        self.log("suppression de rôle", removed);
    }
}
