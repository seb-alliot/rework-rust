//! What a restoration would change, which the bot works out without applying it, and
//! the window that shows it before it is confirmed.
use runique::prelude::*;

use dashboard_frame::visit::member_visit::Visit;
use guild_core::modules;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

use super::PATH;

const PART: &str = "pages/dashboard/configuration/_restore_preview.html";

const TEXTS: &[&str] = &[
    "backups_preview_error",
    "backups_preview_kept",
    "backups_preview_modules",
    "backups_preview_new",
    "backups_preview_none",
    "backups_preview_retry",
    "backups_preview_title",
];

/// The settings of a role or of a channel, as the bot names them.
const CHANGES: [(&str, &str); 14] = [
    ("name", "backups_change_name"),
    ("color", "backups_change_color"),
    ("hoist", "backups_change_hoist"),
    ("position", "backups_change_position"),
    ("permissions", "backups_change_permissions"),
    ("mentionable", "backups_change_mentionable"),
    ("icon", "backups_change_icon"),
    ("unicodeEmoji", "backups_change_unicode_emoji"),
    ("topic", "backups_change_topic"),
    ("nsfw", "backups_change_nsfw"),
    ("rateLimitPerUser", "backups_change_rate_limit_per_user"),
    ("bitrate", "backups_change_bitrate"),
    ("userLimit", "backups_change_user_limit"),
    ("parent", "backups_change_parent"),
];

/// The backup about to be restored.
#[derive(Serialize)]
pub(super) struct Restoring {
    address: String,
    preview: String,
    question: String,
}

/// `RestorePreview` of the bot.
#[derive(Deserialize)]
struct Preview {
    roles: Items,
    channels: Items,
    emojis: Vec<String>,
    stickers: Vec<String>,
    members: i64,
    messages: i64,
    modules: Vec<ModuleChanges>,
}

#[derive(Deserialize)]
struct Items {
    created: Vec<String>,
    updated: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    name: String,
    restored_name: Option<String>,
    changes: Vec<String>,
}

#[derive(Deserialize)]
struct ModuleChanges {
    module: String,
    settings: usize,
    created: usize,
    updated: usize,
}

/// What `pages/dashboard/configuration/_restore_preview.html` shows.
#[derive(Serialize)]
struct PreviewPart {
    address: String,
    /// `None` when it failed.
    preview: Option<ShownPreview>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownPreview {
    sections: Vec<Section>,
    modules: Vec<ShownModule>,
    members: String,
    messages: String,
}

#[derive(Serialize)]
struct Section {
    label: String,
    summary: String,
    created: Vec<String>,
    updated: Vec<ShownItem>,
}

#[derive(Serialize)]
struct ShownItem {
    name: String,
    changes: String,
}

#[derive(Serialize)]
struct ShownModule {
    name: String,
    summary: String,
}

#[derive(Deserialize)]
pub struct Previewed {
    backup_id: String,
}

/// `GET /backups/{backup_id}/restore-preview`, asked once the window is open.
pub async fn restore_preview(Path(previewed): Path<Previewed>, visit: Visit) -> Response {
    let path = preview_path(&previewed.backup_id);
    let preview = visit.ask_bot_to_work::<Preview>(&path).await;
    let part = PreviewPart {
        address: link_to(visit.guild_id(), &path),
        preview: preview.map(Preview::shown),
        text: kept_texts(TEXTS),
    };
    visit.show_part(PART, "restoring", &part).await
}

fn preview_path(id: &str) -> String {
    format!(
        "{PATH}/{}/restore-preview",
        runique::urlencoding::encode(id)
    )
}

impl Restoring {
    pub(super) fn of(guild_id: &str, id: &str, name: &str) -> Self {
        Self {
            address: link_to(
                guild_id,
                &format!("{PATH}/{}/restore", runique::urlencoding::encode(id)),
            ),
            preview: link_to(guild_id, &preview_path(id)),
            question: text_with("backups_restore_confirm", &[("name", name)]),
        }
    }
}

impl Preview {
    fn shown(self) -> ShownPreview {
        let sections = [
            ("backups_opt_roles", self.roles),
            ("backups_opt_channels", self.channels),
            ("backups_opt_emojis", Items::only_created(self.emojis)),
            ("backups_opt_stickers", Items::only_created(self.stickers)),
        ];
        let told = |count: i64, name: &str| match count {
            0 => String::new(),
            count => text_with(name, &[("count", &number(count))]),
        };
        ShownPreview {
            sections: sections
                .into_iter()
                .filter(|(_, items)| !items.created.is_empty() || !items.updated.is_empty())
                .map(|(label, items)| items.shown(text(label)))
                .collect(),
            modules: self.modules.into_iter().map(ModuleChanges::shown).collect(),
            members: told(self.members, "backups_preview_members"),
            messages: told(self.messages, "backups_preview_messages"),
        }
    }
}

impl Items {
    fn only_created(created: Vec<String>) -> Self {
        Self {
            created,
            updated: Vec::new(),
        }
    }

    fn shown(self, label: String) -> Section {
        Section {
            label,
            summary: summary(0, self.created.len(), self.updated.len()),
            created: self.created,
            updated: self.updated.into_iter().map(Item::shown).collect(),
        }
    }
}

impl Item {
    fn shown(self) -> ShownItem {
        let changes: Vec<String> = self.changes.iter().map(|key| change_name(key)).collect();
        ShownItem {
            name: match self.restored_name {
                Some(restored) => text_with(
                    "backups_preview_renamed",
                    &[("name", &self.name), ("restored", &restored)],
                ),
                None => self.name,
            },
            changes: changes.join(", "),
        }
    }
}

impl ModuleChanges {
    fn shown(self) -> ShownModule {
        ShownModule {
            summary: summary(self.settings, self.created, self.updated),
            name: match modules::find(&self.module) {
                Some(module) => text(&format!("mod_{}_name", module.key)),
                None => self.module,
            },
        }
    }
}

fn change_name(key: &str) -> String {
    CHANGES
        .iter()
        .find(|(change, _)| *change == key)
        .map_or_else(|| key.to_string(), |(_, name)| text(name))
}

/// `Recréés : 2 · Modifiés : 1`, without what counts none.
fn summary(settings: usize, created: usize, updated: usize) -> String {
    let counts = [
        (settings, "backups_preview_settings"),
        (created, "backups_preview_created"),
        (updated, "backups_preview_updated"),
    ];
    let told: Vec<String> = counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| text_with(name, &[("count", &count.to_string())]))
        .collect();
    told.join(" · ")
}
