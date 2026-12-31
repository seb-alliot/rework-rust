//! What differs between two states, field by field, as the dashboard reads it.
use runique::prelude::{serde_json::Value, *};
use twilight_model::{
    channel::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType},
    guild::Permissions,
};

use base_discord::rights::permissions;

#[derive(Serialize)]
pub(super) struct Change {
    pub field: String,
    label: String,
    /// `added`, `removed` or `modified`.
    kind: &'static str,
    #[serde(flatten)]
    difference: Difference,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Difference {
    Value {
        before: Value,
        after: Value,
    },
    List {
        added: Vec<String>,
        removed: Vec<String>,
    },
    Rule {
        added: Vec<&'static str>,
        removed: Vec<&'static str>,
        /// What the channel doesn't settle any more.
        reset: Vec<&'static str>,
    },
}

/// The fields, each with its label, that differ. Discord writes nothing in several ways.
pub(super) fn of_fields(before: &Value, after: &Value, fields: &[(&str, &str)]) -> Vec<Change> {
    let is_empty = |value: &Value| Value::is_null(value) || value.as_str() == Some("");
    let differences = fields.iter().filter_map(|(field, label)| {
        let (old, new) = (&before[*field], &after[*field]);
        let (was_empty, is_empty) = (is_empty(old), is_empty(new));
        if old == new || (was_empty && is_empty) {
            return None;
        }
        let kind = match (was_empty, is_empty) {
            (true, _) => "added",
            (_, true) => "removed",
            _ => "modified",
        };
        Some(Change {
            field: (*field).to_string(),
            label: (*label).to_string(),
            kind,
            difference: Difference::Value {
                before: old.clone(),
                after: new.clone(),
            },
        })
    });
    differences.collect()
}

/// `None` when nothing came or went.
pub(super) fn of_list(
    field: &str,
    label: &str,
    added: Vec<String>,
    removed: Vec<String>,
) -> Option<Change> {
    (!added.is_empty() || !removed.is_empty()).then(|| Change {
        field: field.to_string(),
        label: label.to_string(),
        kind: "modified",
        difference: Difference::List { added, removed },
    })
}

/// Those of `these` that aren't among `others`.
pub(super) fn only_in(these: &[String], others: &[String]) -> Vec<String> {
    let only = these.iter().filter(|item| !others.contains(item));
    only.cloned().collect()
}

/// The rules of a channel, one role or member after the other.
pub(super) fn of_rules(
    before: &[PermissionOverwrite],
    after: &[PermissionOverwrite],
    names: &HashMap<u64, String>,
) -> Vec<Change> {
    let find = |rules: &[PermissionOverwrite], rule: &PermissionOverwrite| {
        rules.iter().find(|other| other.id == rule.id).copied()
    };
    let kept = before.iter().map(|rule| (Some(*rule), find(after, rule)));
    let new = after.iter().filter(|rule| find(before, rule).is_none());
    let rules = kept.chain(new.map(|rule| (None, Some(*rule))));
    rules
        .filter_map(|(old, new)| of_rule(old, new, names))
        .collect()
}

fn of_rule(
    old: Option<PermissionOverwrite>,
    new: Option<PermissionOverwrite>,
    names: &HashMap<u64, String>,
) -> Option<Change> {
    let rule = new.or(old)?;
    let none = Permissions::empty();
    // Refused wins over allowed.
    let settled = |rule: Option<PermissionOverwrite>| {
        rule.map_or((none, none), |rule| (rule.allow - rule.deny, rule.deny))
    };
    let ((allowed, denied), (allows, denies)) = (settled(old), settled(new));
    let added = allows - allowed;
    let removed = denies - denied;
    let reset = (allowed | denied) - (allows | denies);
    if (added | removed | reset).is_empty() {
        return None;
    }
    let id = rule.id.get();
    let sign = if rule.kind == PermissionOverwriteType::Member {
        ""
    } else {
        "@"
    };
    let kind = match (old, new) {
        (None, _) => "added",
        (_, None) => "removed",
        _ => "modified",
    };
    Some(Change {
        field: format!("overwrite:{id}"),
        label: format!("Permissions - {sign}{}", name_in(names, id)),
        kind,
        difference: Difference::Rule {
            added: permission_names(added),
            removed: permission_names(removed),
            reset: permission_names(reset),
        },
    })
}

/// Its number, for want of a name.
pub(super) fn name_in(names: &HashMap<u64, String>, id: u64) -> String {
    names.get(&id).cloned().unwrap_or_else(|| id.to_string())
}

pub(super) fn permission_names(permissions: Permissions) -> Vec<&'static str> {
    let mut names = permissions::names(u128::from(permissions.bits()));
    names.sort_unstable();
    names
}
