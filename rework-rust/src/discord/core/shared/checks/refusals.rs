//! What keeps the bot from answering, in the order the TypeScript bot checks it.
use runique::{prelude::*, translation::Lang};

use crate::{
    checks::{failures::Failed, flags},
    language::{said, said_with},
    sending::calls::{Call, CommandCall},
    server::{progression, servers},
};
use base_bot::presence;
use base_database::db::read_column;
use base_redis::shared_with_bot::kept_as;
use entities_settings::dashboard_settings;
use guild_core::{modules, user::access::is_bot_admin};
use runique::prelude::serde_json::Value;

/// A longer list of mentions would be cut by Discord.
const MOST_CHANNELS: usize = 10;

/// Why nobody, or not this member, may use the bot; `None` when it is open.
pub async fn of_the_bot(call: &Call) -> Result<Option<String>, Failed> {
    if flags::is_banned(&call.user_id) {
        return Ok(Some(said(call.lang, "y3_index_global_ban")));
    }
    if flags::is_closed() && !is_bot_admin(&call.engine.db, &call.user_id).await? {
        return Ok(Some(said(call.lang, "y3_index_maintenance")));
    }
    // Aside: nobody waits for the other bot because of this.
    if presence::is_uncertain() {
        tokio::spawn(presence::refresh());
    }
    Ok(presence::is_blocked()
        .then(|| format!("❌ {}", said(call.lang, "x10_instance_blocked_message"))))
}

/// Why the server doesn't run the `module` asked for.
pub async fn of_the_module(call: &Call, module: Option<&str>) -> Result<Option<String>, Failed> {
    let (Some(guild_id), Some(key)) = (&call.guild_id, module) else {
        return Ok(None);
    };
    if servers::runs(&call.engine, guild_id, key).await? {
        return Ok(None);
    }
    let name = modules::find(key).map_or(key, |module| module.name.as_str());
    let refusal = said_with(call.lang, "y3_index_module_disabled", &[("module", name)]);
    Ok(Some(refusal))
}

/// Why the server keeps this member, or this channel, out of what gives levels and coins.
/// Who administers it always gets through, to put a balance right from anywhere.
pub async fn of_progression(call: &Call, module: Option<&str>) -> Option<String> {
    let settings = call.settings.as_ref()?;
    if !module.is_some_and(progression::is_about) || call.member.is_none() || call.is_privileged {
        return None;
    }
    progression::is_kept_out(settings, &call.user_id, &call.role_ids, call.place())
        .await
        .then(|| said(call.lang, "y3_index_progression_blocked"))
}

/// Why the server keeps the command from this member or this channel.
pub async fn of_the_server(call: &CommandCall) -> Result<Option<String>, Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(None);
    };
    let rules = rules_of(&call.engine, guild_id).await?;
    let name = call.command.name.as_str();
    let rule = rules.as_array().into_iter().flatten().find(|rule| {
        let ruled = rule["commandName"].as_str();
        ruled.is_some_and(|ruled| ruled.trim() == name)
    });
    let refusal = rule.and_then(|rule| Rule::read(rule).refusal(call));
    Ok(refusal.map(|reason| format!("❌ {reason}")))
}

async fn rules_of(engine: &AEngine, guild_id: &str) -> Result<Value, DbErr> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Settings {
        #[serde(default)]
        command_restrictions: Value,
    }

    /// What the TypeScript bot keeps, beside the time it read it.
    #[derive(Deserialize)]
    struct Kept {
        v: Settings,
    }

    let key = format!("guild:{guild_id}:dashboard_settings");
    if let Some(kept) = kept_as::<Kept>(engine, &key).await {
        return Ok(kept.v.command_restrictions);
    }
    let rules = read_column::<dashboard_settings::Entity, Option<Value>>(
        &engine.db,
        dashboard_settings::Column::CommandRestrictions,
        (dashboard_settings::Column::GuildId, guild_id),
    )
    .await?;
    Ok(rules.flatten().unwrap_or_default())
}

/// Who may use a command, and where: identifiers. An empty list of what is allowed
/// allows everything.
struct Rule {
    is_on: bool,
    allowed_channels: Vec<String>,
    blocked_channels: Vec<String>,
    allowed_roles: Vec<String>,
    blocked_roles: Vec<String>,
    allowed_users: Vec<String>,
    blocked_users: Vec<String>,
}

impl Rule {
    fn read(saved: &Value) -> Self {
        let ids = |name: &str| -> Vec<String> {
            let sent = saved[name].as_array().into_iter().flatten();
            sent.filter_map(Value::as_str)
                .map(|id| id.chars().filter(char::is_ascii_digit).collect())
                .filter(|id: &String| !id.is_empty())
                .collect()
        };
        Self {
            is_on: saved["enabled"] != Value::Bool(false),
            allowed_channels: ids("allowedChannelIds"),
            blocked_channels: ids("blockedChannelIds"),
            allowed_roles: ids("allowedRoleIds"),
            blocked_roles: ids("blockedRoleIds"),
            allowed_users: ids("allowedUserIds"),
            blocked_users: ids("blockedUserIds"),
        }
    }

    fn refusal(&self, call: &Call) -> Option<String> {
        let because = |name: &str| Some(said(call.lang, name));
        // Turned off, it is for everyone: the dashboard turns it on again.
        if !self.is_on {
            return because("x11_cmdaccess_disabled");
        }
        if call.is_privileged {
            return None;
        }
        if self.blocked_users.contains(&call.user_id) {
            return because("x11_cmdaccess_user_blocked");
        }
        if !self.allowed_users.is_empty() && !self.allowed_users.contains(&call.user_id) {
            return because("x11_cmdaccess_user_not_allowed");
        }
        let (channels, roles) = (&call.channel_ids, &call.role_ids);
        if !channels.is_empty() {
            if share_one(&self.blocked_channels, channels) {
                return because("x11_cmdaccess_channel_blocked");
            }
            if !self.allowed_channels.is_empty() && !share_one(&self.allowed_channels, channels) {
                let places = written_channels(&self.allowed_channels, call.lang);
                let values = [("channels", places.as_str())];
                return Some(said_with(call.lang, "x11_cmdaccess_channel_only", &values));
            }
        }
        if share_one(&self.blocked_roles, roles) {
            return because("x11_cmdaccess_role_blocked");
        }
        if !self.allowed_roles.is_empty() && !share_one(&self.allowed_roles, roles) {
            return because("x11_cmdaccess_role_not_allowed");
        }
        None
    }
}

fn share_one(some: &[String], others: &[String]) -> bool {
    some.iter().any(|id| others.contains(id))
}

fn written_channels(ids: &[String], lang: Lang) -> String {
    let shown = ids.iter().take(MOST_CHANNELS);
    let mut shown: Vec<String> = shown.map(|id| format!("<#{id}>")).collect();
    let hidden = ids.len() - shown.len();
    if hidden > 0 {
        let (count, plural) = (hidden.to_string(), if hidden > 1 { "s" } else { "" });
        let values = [("n", count.as_str()), ("s", plural)];
        shown.push(said_with(lang, "x11_cmdaccess_others", &values));
    }
    let label = said(
        lang,
        if ids.len() > 1 {
            "x11_cmdaccess_channels_plural"
        } else {
            "x11_cmdaccess_channel_single"
        },
    );
    match shown.split_last() {
        Some((last, before)) if !before.is_empty() => {
            let before = before.join(", ");
            let values = [("label", label.as_str()), ("head", &before), ("last", last)];
            said_with(lang, "x11_cmdaccess_list_and", &values)
        }
        _ => format!("{label} {}", shown.concat()),
    }
}
