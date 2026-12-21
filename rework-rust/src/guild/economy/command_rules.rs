//! The rules of access to the bot's commands, which the dashboard keeps with
//! its own settings. The bot reads them before each command: the channels of
//! the game and the gambling games open are written there, so it has a single
//! place to look at.
use runique::{prelude::*, utils::aliases::ADb};
use serde_json::Value;

use crate::{common::format::strings_in, entities::dashboard_settings as settings};

/// Who may use a command, and where. A command without a rule is open to all.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub command_name: String,
    /// Off, the command is closed to everyone, administrators included.
    pub enabled: bool,
    pub allowed_channel_ids: Vec<String>,
    blocked_channel_ids: Vec<String>,
    allowed_role_ids: Vec<String>,
    blocked_role_ids: Vec<String>,
    allowed_user_ids: Vec<String>,
    blocked_user_ids: Vec<String>,
}

impl Rule {
    /// The rule of a command nothing restricts yet.
    pub fn open(command: &str) -> Self {
        Self {
            command_name: command.to_string(),
            enabled: true,
            allowed_channel_ids: Vec::new(),
            blocked_channel_ids: Vec::new(),
            allowed_role_ids: Vec::new(),
            blocked_role_ids: Vec::new(),
            allowed_user_ids: Vec::new(),
            blocked_user_ids: Vec::new(),
        }
    }

    /// Whether the rule says nothing: it is then removed instead of kept.
    pub fn is_blank(&self) -> bool {
        self.enabled
            && self.allowed_channel_ids.is_empty()
            && self.blocked_channel_ids.is_empty()
            && self.allowed_role_ids.is_empty()
            && self.blocked_role_ids.is_empty()
            && self.allowed_user_ids.is_empty()
            && self.blocked_user_ids.is_empty()
    }

    fn read(saved: &Value) -> Option<Self> {
        let name = saved.get("commandName")?.as_str()?.trim();
        if name.is_empty() {
            return None;
        }
        let ids = |key: &str| discord_ids(saved.get(key).into_iter().flat_map(strings_in));
        Some(Self {
            command_name: name.to_string(),
            enabled: saved.get("enabled") != Some(&Value::Bool(false)),
            allowed_channel_ids: ids("allowedChannelIds"),
            blocked_channel_ids: ids("blockedChannelIds"),
            allowed_role_ids: ids("allowedRoleIds"),
            blocked_role_ids: ids("blockedRoleIds"),
            allowed_user_ids: ids("allowedUserIds"),
            blocked_user_ids: ids("blockedUserIds"),
        })
    }
}

/// Identifiers kept to their digits, each once, the empty ones left out.
pub fn discord_ids<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in sent {
        let id: String = id.chars().filter(char::is_ascii_digit).collect();
        if !id.is_empty() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// The rules of the server, without the entries that make no sense.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Vec<Rule>, DbErr> {
    let saved: Option<Option<Value>> = settings::Entity::find_by_id(guild_id)
        .select_only()
        .column(settings::Column::CommandRestrictions)
        .into_tuple()
        .one(db)
        .await?;
    let saved = saved.flatten();
    Ok(saved
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Rule::read)
        .collect())
}

/// Saves the rules, on a server that may never have saved any setting.
pub async fn save(db: &ADb, guild_id: &str, rules: &[Rule]) -> Result<(), DbErr> {
    let rules = serde_json::to_value(rules).map_err(|error| DbErr::Json(error.to_string()))?;
    match settings::Entity::find_by_id(guild_id).one(db).await? {
        Some(saved) => {
            let mut saved: settings::ActiveModel = saved.into();
            saved.command_restrictions = Set(Some(rules));
            saved.update(db).await?;
        }
        None => {
            settings::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                command_restrictions: Set(Some(rules)),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
    }
    Ok(())
}

/// Whether each of `commands` is on. A command without a rule is.
pub fn enabled<'a>(rules: &[Rule], commands: &[&'a str]) -> Vec<(&'a str, bool)> {
    commands
        .iter()
        .map(|command| {
            let rule = rules.iter().find(|rule| rule.command_name == *command);
            (*command, rule.is_none_or(|rule| rule.enabled))
        })
        .collect()
}

/// Turns commands on or off, leaving the channels, roles and members of their
/// rules as they are: they apply again once the command is back on.
pub fn switch(rules: &mut Vec<Rule>, switched: &[(&str, bool)]) {
    let wanted = |command: &str| {
        switched
            .iter()
            .find(|(switched, _)| *switched == command)
            .map(|(_, enabled)| *enabled)
    };
    for rule in rules.iter_mut() {
        if let Some(enabled) = wanted(&rule.command_name) {
            rule.enabled = enabled;
        }
    }
    rules.retain(|rule| wanted(&rule.command_name).is_none() || !rule.is_blank());
    for (command, enabled) in switched {
        let is_ruled = rules.iter().any(|rule| rule.command_name == *command);
        if !enabled && !is_ruled {
            let mut rule = Rule::open(command);
            rule.enabled = false;
            rules.push(rule);
        }
    }
}
