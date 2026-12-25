//! The rules on the servers and the files.
use runique::prelude::*;

use super::{SavedRule, SavedRules};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// The families of files, with their label: a text, or what is written the same
/// in every language.
const FILE_GROUPS: [(&str, &str); 6] = [
    ("EXECUTABLES", "sff_group_executables"),
    ("IMAGES", "sff_group_images"),
    ("VIDEOS", "sff_group_videos"),
    ("AUDIO", "Audio"),
    ("ARCHIVES", "sff_group_archives"),
    ("DOCUMENTS", "sff_group_documents"),
];

#[derive(Serialize)]
pub(super) struct OtherServer {
    id: String,
    name: String,
    remove: String,
}

/// A family of files, as a box to tick.
#[derive(Serialize)]
pub(super) struct Group {
    value: &'static str,
    label: String,
    extensions: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct Rules {
    pub(super) title: String,
    pub(super) list: Vec<Rule>,
    pub(super) has_room: bool,
    /// The families the new rule names.
    pub(super) groups: Vec<Group>,
}

#[derive(Serialize)]
pub(super) struct Rule {
    id: String,
    title: String,
    files: String,
}

/// The channels and the categories a rule can be for, as `(id, name)`.
pub(super) async fn targets(visit: &Visit) -> Vec<(String, String)> {
    let targets = server_choices::categories_and_channels(visit).await;
    let targets = targets.unwrap_or_default().into_iter();
    targets.map(|Choice { id, name }| (id, name)).collect()
}

/// The families of files, ticked as in the field `name` of `form`.
pub(super) fn groups(rules: &SavedRules, form: &Forms, name: &str) -> Vec<Group> {
    let ticked = form.fields()[name].value();
    FILE_GROUPS
        .iter()
        .map(|(value, label)| Group {
            value,
            label: label_text(label),
            extensions: rules
                .groups
                .get(*value)
                .map(|extensions| extensions.join(", "))
                .unwrap_or_default(),
            is_on: ticked.split(',').any(|ticked| ticked.trim() == *value),
        })
        .collect()
}

impl OtherServer {
    /// `entry`: `<id>|<name>`.
    pub(super) fn of(entry: String) -> Self {
        let (id, name) = entry.split_once('|').unwrap_or((&entry, ""));
        let name = if name.is_empty() { id } else { name }.to_string();
        Self {
            remove: text_with("sff_remove_server", &[("name", &name)]),
            name,
            id: id.to_string(),
        }
    }
}

impl Rule {
    pub(super) fn of(rule: SavedRule, targets: &[(String, String)]) -> Self {
        let target = targets
            .iter()
            .find(|(id, _)| *id == rule.target_id)
            .map_or(rule.target_id.as_str(), |(_, name)| name);
        let mode = text(if rule.mode == "WHITELIST" {
            "sff_whitelist_lower"
        } else {
            "sff_blacklist_lower"
        });
        let groups = rule.groups.iter().map(|group| {
            FILE_GROUPS
                .iter()
                .find(|(value, _)| value == group)
                .map_or_else(|| group.clone(), |(_, label)| label_text(label))
        });
        let files: Vec<String> = groups
            .chain(
                rule.extensions
                    .iter()
                    .map(|extension| format!(".{extension}")),
            )
            .collect();
        Self {
            title: format!("{target} · {mode}"),
            files: if files.is_empty() {
                text("sff_no_extension")
            } else {
                files.join(", ")
            },
            id: rule.id,
        }
    }
}

pub(super) fn count_of(label: &str, count: usize, most: usize) -> String {
    text_with(
        label,
        &[("count", &count.to_string()), ("max", &most.to_string())],
    )
}

fn label_text(label: &str) -> String {
    if label.contains('_') {
        text(label)
    } else {
        label.to_string()
    }
}
