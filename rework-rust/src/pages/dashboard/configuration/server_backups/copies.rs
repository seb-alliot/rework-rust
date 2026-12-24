//! The copies in the list, and the form of a new one.
use runique::prelude::*;

use formulaires::server_backups::{MESSAGES, NewBackup, PARTS};
use pages_core::dashboard::shared::writing::translated_texts::{decimal, number, text, text_with};

/// A backup, as the bot answers it. Its content, which can be heavy, isn't read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Backup {
    id: String,
    name: String,
    description: Option<String>,
    server_name: String,
    server_icon: Option<String>,
    pub(super) created_at: DateTime<Utc>,
    created_by_username: String,
    #[serde(default)]
    is_preset: bool,
    roles_count: i64,
    channels_count: i64,
    members_count: i64,
    emojis_count: i64,
    stickers_count: i64,
    size_bytes: i64,
    include_messages: bool,
    include_members: bool,
    include_roles: bool,
    include_channels: bool,
    include_emojis: bool,
    include_stickers: bool,
}

#[derive(Serialize)]
pub(super) struct Card {
    id: String,
    name: String,
    description: Option<String>,
    server: String,
    icon_url: Option<String>,
    date: String,
    author: String,
    is_preset: bool,
    facts: Vec<Fact>,
    parts: Vec<String>,
    restore_question: String,
    delete_question: String,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    label: String,
}

/// The backup being asked for.
#[derive(Serialize)]
pub(super) struct Editor {
    pub(super) form: NewBackup,
    has_messages: bool,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct Part {
    name: &'static str,
    label: String,
    is_held: bool,
}

impl Backup {
    pub(super) fn shown(self, date: String) -> Card {
        let named = |name: &str| text_with(name, &[("name", &self.name)]);
        let fact = |icon, name: &str, count: i64| Fact {
            icon,
            label: text_with(name, &[("count", &number(count))]),
        };
        Card {
            restore_question: format!(
                "{}\n\n{}",
                named("backups_restore_confirm"),
                text("backups_restore_warning")
            ),
            delete_question: format!(
                "{}\n\n{}",
                named("backups_delete_confirm"),
                text("backups_irreversible")
            ),
            facts: vec![
                fact("award", "backups_count_roles", self.roles_count),
                fact("hash", "backups_count_channels", self.channels_count),
                fact("user", "backups_count_members", self.members_count),
                fact("smile", "backups_count_emojis", self.emojis_count),
                Fact {
                    icon: "sticker",
                    label: text_with(
                        "backups_count_stickers",
                        &[
                            ("count", &number(self.stickers_count)),
                            ("size", &size_of(self.size_bytes)),
                        ],
                    ),
                },
            ],
            parts: [
                (self.include_messages, "backups_opt_messages"),
                (self.include_members, "backups_opt_members"),
                (self.include_roles, "backups_opt_roles"),
                (self.include_channels, "backups_opt_channels"),
                (self.include_emojis, "backups_opt_emojis"),
                (self.include_stickers, "backups_opt_stickers"),
            ]
            .into_iter()
            .filter(|(is_included, _)| *is_included)
            .map(|(_, name)| text(name))
            .collect(),
            author: text_with("backups_author", &[("user", &self.created_by_username)]),
            id: self.id,
            name: self.name,
            description: self.description.filter(|text| !text.is_empty()),
            server: self.server_name,
            icon_url: self.server_icon,
            is_preset: self.is_preset,
            date,
        }
    }
}

impl Editor {
    pub(super) fn around(form: NewBackup) -> Self {
        Self {
            has_messages: form.holds(MESSAGES),
            parts: PARTS
                .iter()
                .map(|(name, _, label)| Part {
                    name,
                    label: text(label),
                    is_held: form.holds(name),
                })
                .collect(),
            form,
        }
    }
}

/// `1,5 MB`.
fn size_of(bytes: i64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for larger in ["KB", "MB", "GB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = larger;
    }
    format!("{} {unit}", decimal(size, 2))
}
