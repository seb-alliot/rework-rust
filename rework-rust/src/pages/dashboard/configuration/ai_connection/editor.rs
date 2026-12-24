//! The form of a key.
use runique::prelude::*;

use guild_mcp_keys::formulaires::NewKey;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// What a key may read or do, in the order Svelte lists them.
const PERMISSIONS: [(&str, &str); 18] = [
    ("READ_STATS", "read_stats"),
    ("READ_MEMBERS", "read_members"),
    ("READ_SANCTIONS", "read_sanctions"),
    ("READ_STAFF", "read_staff"),
    ("READ_TICKETS", "read_tickets"),
    ("READ_COMMUNITY", "read_community"),
    ("READ_ECONOMY", "read_economy"),
    ("READ_MODERATION", "read_moderation"),
    ("READ_ANALYTICS", "read_analytics"),
    ("WRITE_SANCTIONS", "write_sanctions"),
    ("WRITE_MESSAGES", "write_messages"),
    ("WRITE_TICKETS", "write_tickets"),
    ("WRITE_COMMUNITY", "write_community"),
    ("WRITE_MEMBERS", "write_members"),
    ("READ_WORKFLOWS", "read_workflows"),
    ("WRITE_WORKFLOWS", "write_workflows"),
    ("READ_SITE", "read_site"),
    ("WRITE_SITE", "write_site"),
];

/// The key being asked for.
#[derive(Serialize)]
pub(super) struct Editor {
    pub(super) form: NewKey,
    permissions_error: Option<String>,
    sections: Vec<Section>,
    presets: Vec<Preset>,
    /// `{selected}` and `{total}`, `{read}` and `{write}` left to the script.
    count: String,
    summary: String,
}

#[derive(Serialize)]
pub(super) struct Permission {
    value: String,
    label: String,
    description: String,
    /// The description in the form, without its leading `⚠`.
    hint: String,
    is_write: bool,
}

#[derive(Serialize)]
struct Choice {
    permission: Permission,
    is_ticked: bool,
}

#[derive(Serialize)]
struct Section {
    title: String,
    hint: String,
    icon: &'static str,
    is_write: bool,
    choices: Vec<Choice>,
}

#[derive(Serialize)]
struct Preset {
    label: String,
    hint: String,
    icon: &'static str,
    /// The permissions it ticks, separated by spaces.
    ticks: String,
}

pub(super) fn permission(value: &str) -> Permission {
    let key = PERMISSIONS
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, key)| *key);
    let description: String = key
        .map(|key| text(&format!("mcp_perm_{key}_desc")))
        .unwrap_or_default();
    Permission {
        value: value.to_string(),
        hint: description.trim_start_matches('⚠').trim_start().to_string(),
        description,
        label: key.map_or_else(
            || value.to_string(),
            |key| text(&format!("mcp_perm_{key}_label")),
        ),
        is_write: value.starts_with("WRITE_"),
    }
}

impl Editor {
    pub(super) fn around(form: NewKey) -> Self {
        let ticked = form.permissions();
        let all: Vec<Choice> = PERMISSIONS
            .iter()
            .map(|(value, _)| Choice {
                is_ticked: ticked.contains(value),
                permission: permission(value),
            })
            .collect();
        let joined = |list: &[Choice]| {
            list.iter()
                .map(|each| each.permission.value.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let every = joined(&all);
        let (reads, writes): (Vec<Choice>, Vec<Choice>) =
            all.into_iter().partition(|each| !each.permission.is_write);
        Self {
            permissions_error: form.forms().errors().remove("permissions"),
            presets: vec![
                Preset {
                    label: text("mcp_preset_read_only"),
                    hint: text("mcp_preset_read_only_hint"),
                    icon: "eye",
                    ticks: joined(&reads),
                },
                Preset {
                    label: text("mcp_preset_all"),
                    hint: text("mcp_preset_all_hint"),
                    icon: "zap",
                    ticks: every,
                },
                Preset {
                    label: text("mcp_preset_none"),
                    hint: text("mcp_preset_none_hint"),
                    icon: "rotate-ccw",
                    ticks: String::new(),
                },
            ],
            sections: vec![
                Section {
                    title: text("mcp_perm_read_section"),
                    hint: text("mcp_perm_read_section_hint"),
                    icon: "eye",
                    is_write: false,
                    choices: reads,
                },
                Section {
                    title: text("mcp_perm_write_section"),
                    hint: text("mcp_perm_write_section_hint"),
                    icon: "edit-3",
                    is_write: true,
                    choices: writes,
                },
            ],
            count: text_with(
                "mcp_perm_count",
                &[("selected", "{selected}"), ("total", "{total}")],
            ),
            summary: text_with("mcp_summary", &[("read", "{read}"), ("write", "{write}")]),
            form,
        }
    }
}
