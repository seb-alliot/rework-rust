//! What the bot answers of the sections of the dashboard and of who may use them.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

/// `/notifications/features`
#[derive(Deserialize)]
pub struct Features {
    pub features: Vec<Feature>,
}

/// A section of the dashboard: a module, or an older one the registry lacks.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub feature_key: String,
    #[serde(default)]
    pub feature_name: String,
    pub channel_id: Option<String>,
    pub notification_role_id: Option<String>,
    #[serde(default)]
    pub notify_via_discord_channel: bool,
    #[serde(default, rename = "notifyViaDM")]
    pub notify_via_dm: bool,
    /// Without a rule, the whole staff sees the section.
    #[serde(default)]
    pub role_access_by_role: Vec<Rule>,
    #[serde(default)]
    pub key_access: Vec<Rule>,
    /// Replaced as a whole when it is saved.
    pub metadata: Option<Value>,
}

/// What a role or an MCP key may do in a section, as it is saved too.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    #[serde(skip_serializing_if = "Option::is_none")]
    role_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key_id: Option<String>,
    #[serde(default)]
    pub can_view: bool,
    #[serde(default)]
    pub can_moderate: bool,
    #[serde(default)]
    pub can_configure: bool,
    #[serde(default)]
    pub can_delete: bool,
}

impl Rule {
    pub fn is_of(&self, holder: &str) -> bool {
        [&self.role_id, &self.key_id]
            .into_iter()
            .any(|id| id.as_deref() == Some(holder))
    }
}

/// `/mcp-keys`
#[derive(Deserialize)]
pub struct McpKey {
    pub id: String,
    pub name: String,
}

/// The roles of `/state`, the highest first.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Roles {
    #[serde(default)]
    pub discord_roles: Vec<Role>,
    /// Those that open the dashboard: a rule on another has no effect.
    #[serde(default)]
    pub staff_role_ids: Vec<String>,
}

#[derive(Deserialize)]
pub struct Role {
    pub id: String,
    pub name: String,
    /// Black for a role without one.
    #[serde(default)]
    pub color: String,
}
