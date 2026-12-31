//! What the dashboard keeps for itself.
use runique::prelude::{serde_json::Value, *};

use base_writing::format::strings_in;
use entities_settings::dashboard_settings;

use crate::server_row::ServerRow;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences<'a> {
    command_restrictions: Vec<CommandRule<'a>>,
    sidebar_favorites: Vec<&'a str>,
    message_template: &'a str,
    notifications: Notifications<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notifications<'a> {
    discord_channel: String,
    email: &'a str,
    email_enabled: bool,
    cloud_backup: bool,
    debug_log: bool,
    kill_switch_enabled: bool,
    severity_by_module: Vec<Severity<'a>>,
}

impl<'a> Preferences<'a> {
    pub fn of(guild: &ServerRow, runtime: &'a dashboard_settings::Model) -> Self {
        Self {
            command_restrictions: command_restrictions(runtime.command_restrictions.as_ref()),
            sidebar_favorites: runtime
                .sidebar_favorites
                .iter()
                .flatten()
                .map(String::as_str)
                .filter(|path| path.starts_with('/'))
                .collect(),
            message_template: &runtime.message_template,
            notifications: Notifications {
                discord_channel: guild
                    .status_check_channel_id
                    .as_ref()
                    .map_or_else(|| "#alertes-redaction".to_string(), |id| format!("<#{id}>")),
                email: &runtime.email,
                email_enabled: runtime.email_enabled,
                cloud_backup: runtime.cloud_backup,
                debug_log: runtime.debug_log,
                kill_switch_enabled: runtime.kill_switch_enabled,
                severity_by_module: severities(runtime.severity_by_module.as_ref()),
            },
        }
    }
}

/// How much a module may alert.
#[derive(Clone, Copy, Serialize)]
pub struct Severity<'a> {
    module: &'a str,
    level: &'a str,
}

pub const DEFAULT_SEVERITIES: [Severity<'static>; 1] = [Severity {
    module: "Auto-Modération",
    level: "attention",
}];

/// How much each module may alert, without the entries that make no sense.
fn severities(saved: Option<&Value>) -> Vec<Severity<'_>> {
    let known: Vec<Severity> = entries_of(saved)
        .filter_map(|entry| {
            let module = entry.get("module")?.as_str()?;
            let level = entry.get("level")?.as_str()?;
            matches!(level, "off" | "info" | "attention" | "critique")
                .then_some(Severity { module, level })
        })
        .collect();
    if known.is_empty() {
        DEFAULT_SEVERITIES.to_vec()
    } else {
        known
    }
}

/// Who may use a command, and where.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CommandRule<'a> {
    command_name: &'a str,
    enabled: bool,
    allowed_channel_ids: Vec<String>,
    blocked_channel_ids: Vec<String>,
    allowed_role_ids: Vec<String>,
    blocked_role_ids: Vec<String>,
    allowed_user_ids: Vec<String>,
    blocked_user_ids: Vec<String>,
}

fn command_restrictions(saved: Option<&Value>) -> Vec<CommandRule<'_>> {
    entries_of(saved)
        .filter_map(|entry| {
            let command_name = entry.get("commandName")?.as_str()?.trim();
            (!command_name.is_empty()).then(|| CommandRule {
                command_name,
                enabled: entry.get("enabled") != Some(&Value::Bool(false)),
                allowed_channel_ids: ids_in(entry, "allowedChannelIds"),
                blocked_channel_ids: ids_in(entry, "blockedChannelIds"),
                allowed_role_ids: ids_in(entry, "allowedRoleIds"),
                blocked_role_ids: ids_in(entry, "blockedRoleIds"),
                allowed_user_ids: ids_in(entry, "allowedUserIds"),
                blocked_user_ids: ids_in(entry, "blockedUserIds"),
            })
        })
        .collect()
}

/// The entries of a saved list, none when it isn't one.
fn entries_of(saved: Option<&Value>) -> impl Iterator<Item = &Value> {
    saved.and_then(Value::as_array).into_iter().flatten()
}

/// The identifiers under `key`, their digits only, each once.
fn ids_in(entry: &Value, key: &str) -> Vec<String> {
    let mut known = HashSet::new();
    entry
        .get(key)
        .into_iter()
        .flat_map(strings_in)
        .map(|id| id.chars().filter(char::is_ascii_digit).collect::<String>())
        .filter(|id| !id.is_empty() && known.insert(id.clone()))
        .collect()
}
