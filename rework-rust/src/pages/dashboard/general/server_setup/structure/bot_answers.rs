//! What the bot answers about what a server can be laid out with.
use runique::prelude::*;

use super::{modules::MODULES, planned_rows::Access};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What the bot answers to `/server-template`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) locale: String,
    pub(super) plan: Vec<Planned>,
    #[serde(default)]
    pub(super) matches: HashMap<String, Match>,
    #[serde(default)]
    pub(super) inventory: Inventory,
    #[serde(default)]
    pub(super) default_selection: Vec<String>,
    #[serde(default)]
    pub(super) full_selection: Vec<String>,
    #[serde(default)]
    pub(super) missing_permissions: Vec<String>,
    #[serde(default)]
    pub(super) can_create_channels: bool,
    #[serde(default)]
    pub(super) has_log_channel: bool,
    #[serde(default)]
    pub(super) is_administrator: bool,
    pub(super) maturity: Option<Maturity>,
    pub(super) applied: Option<Applied>,
}

/// An element of the plan. The script reads it too.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Planned {
    pub(super) key: String,
    pub(super) section: String,
    /// `role`, `category`, `text`, `voice` or `module`.
    pub(super) kind: String,
    pub(super) parent: Option<String>,
    pub(super) name: String,
    pub(super) wiring: Option<String>,
    /// Whom it is open to.
    #[serde(default)]
    pub(super) audience: String,
    #[serde(default)]
    read_only: bool,
    /// It goes with its section.
    #[serde(default)]
    pub(super) required: bool,
    pub(super) module_id: Option<String>,
    /// The channel that turns this module on.
    pub(super) linked_to: Option<String>,
    /// What it doesn't work without.
    depends_on: Option<String>,
}

/// What the server already has for an element.
#[derive(Deserialize, Serialize)]
pub(super) struct Match {
    pub(super) id: String,
    /// `ref` when Kotbo made it, `name` when its name looks like it.
    pub(super) source: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Inventory {
    pub(super) channels: Vec<ExistingChannel>,
    pub(super) roles: Vec<ExistingRole>,
}

#[derive(Deserialize)]
pub(super) struct ExistingChannel {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: String,
}

#[derive(Deserialize)]
pub(super) struct ExistingRole {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) assignable: bool,
}

#[derive(Deserialize)]
pub(super) struct Maturity {
    pub(super) maturity: String,
    #[serde(default)]
    pub(super) reasons: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Applied {
    pub(super) at: DateTime<Utc>,
    pub(super) by: Option<String>,
    #[serde(default)]
    pub(super) selection: Option<Vec<String>>,
}

impl Planned {
    pub(super) fn is_loose(&self) -> bool {
        self.parent.is_none() && matches!(self.kind.as_str(), "text" | "voice")
    }

    /// Its texts, the name then what it does.
    pub(super) fn module_texts(&self) -> Option<(&'static str, &'static str)> {
        MODULES
            .into_iter()
            .find(|(id, ..)| self.module_id.as_deref() == Some(*id))
            .map(|(_, name, description)| (name, description))
    }

    pub(super) fn module_name(&self) -> String {
        self.module_texts()
            .map_or_else(|| self.name.clone(), |(name, _)| text(name))
    }

    /// `audience`: the one it really has.
    pub(super) fn access_for(&self, audience: &str) -> Option<Access> {
        let is_open = audience == "everyone";
        if is_open && !self.read_only {
            return None;
        }
        let audience = match audience {
            "staff" => Some("st_audience_staff"),
            "member" => Some("st_audience_member"),
            "pending" => Some("st_audience_pending"),
            "everyone" => Some("st_audience_everyone"),
            _ => None,
        };
        let read_only = self.read_only.then_some("st_readonly");
        Some(Access {
            icon: if is_open { "eye" } else { "lock" },
            title: audience
                .into_iter()
                .chain(read_only)
                .map(text)
                .collect::<Vec<_>>()
                .join(" · "),
        })
    }
}
