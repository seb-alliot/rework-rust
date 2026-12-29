//! The rules of access to the bot's commands, which the dashboard keeps with
//! its own settings. The bot reads them before each command: the channels of
//! the game and the gambling games open are written there, so it has a single
//! place to look at.
use std::collections::{HashMap, HashSet};

use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::create_or_change;
use base_writing::format::strings_in;
use entities_settings::dashboard_settings as settings;

/// Who may use a command, and where. A command without a rule is open to all.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub command_name: String,
    /// Off, the command is closed to everyone, administrators included.
    pub enabled: bool,
    pub allowed_channel_ids: Vec<String>,
    blocked_channel_ids: Vec<String>,
    pub allowed_role_ids: Vec<String>,
    pub blocked_role_ids: Vec<String>,
    pub allowed_user_ids: Vec<String>,
    pub blocked_user_ids: Vec<String>,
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
        self.enabled && self.restrictions() == 0
    }

    /// How many channels, roles and members it names.
    pub fn restrictions(&self) -> usize {
        [
            &self.allowed_channel_ids,
            &self.blocked_channel_ids,
            &self.allowed_role_ids,
            &self.blocked_role_ids,
            &self.allowed_user_ids,
            &self.blocked_user_ids,
        ]
        .into_iter()
        .map(Vec::len)
        .sum()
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
    Ok(saved.flatten().as_ref().map(rules_in).unwrap_or_default())
}

/// The rules of `list`, without the entries that make no sense.
pub fn rules_in(list: &Value) -> Vec<Rule> {
    let entries = list.as_array().into_iter().flatten();
    entries.filter_map(Rule::read).collect()
}

/// Saves the rules, on a server that may never have saved any setting.
pub async fn save<C: ConnectionTrait>(db: &C, guild_id: &str, rules: &[Rule]) -> Result<(), DbErr> {
    let rules = serde_json::to_value(rules).map_err(|error| DbErr::Json(error.to_string()))?;
    let row = settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        command_restrictions: Set(Some(rules)),
        ..Default::default()
    };
    create_or_change(db, row, &[settings::Column::GuildId]).await?;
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
    let wanted: HashMap<&str, bool> = switched.iter().copied().collect();
    rules.retain_mut(|rule| {
        let Some(enabled) = wanted.get(rule.command_name.as_str()) else {
            return true;
        };
        rule.enabled = *enabled;
        !rule.is_blank()
    });
    let mut ruled: HashSet<&str> = rules
        .iter()
        .map(|rule| rule.command_name.as_str())
        .collect();
    let closed = switched
        .iter()
        .filter(|(command, enabled)| !enabled && ruled.insert(command))
        .map(|(command, _)| Rule {
            enabled: false,
            ..Rule::open(command)
        })
        .collect::<Vec<_>>();
    rules.extend(closed);
}
