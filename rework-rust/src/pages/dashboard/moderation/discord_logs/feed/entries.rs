//! An entry of the logs, wherever it comes from.
use runique::prelude::*;

use super::{
    address::Source,
    changes::{Change, ChangedValues, KeptChange},
};
use crate::text_comparison::ChangedLine;
use base_writing::{format::is_discord_id, journal_texts::translated};
use entities_measures::audit_event;
use entities_protection::discord_auto_mod_event;
use guild_discord_logs::journal::entries::Entry;
use page_journal_table::details::{
    Author, Names, channel_in, channel_of_field, ids_in, leading_member,
};
use tools::writing::translated_texts::text;

pub struct LogEntry {
    pub id: String,
    pub at: DateTime<Utc>,
    pub actor: Author,
    pub verb: String,
    pub target: Option<Target>,
    pub said: Said,
    pub module: String,
    pub event_type: String,
    pub channel_id: Option<String>,
    pub role_ids: Vec<String>,
    pub changes: Vec<Change>,
    pub is_sensitive: bool,
}

/// Whom, or what, it was done to.
pub struct Target {
    pub kind: TargetKind,
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    Member,
    Role,
    Channel,
    Other,
}

/// What it says besides.
pub enum Said {
    /// The line the bot wrote, with its mentions.
    Line(String),
    Text {
        short: String,
        whole: String,
    },
}

impl LogEntry {
    pub fn of_journal(entry: Entry, source: Source) -> Self {
        // What Discord told names first the member it is about; what the staff did, the
        // member it was done to.
        let is_of_staff = source == Source::Staff;
        let target = leading_member(&entry.details).filter(|_| is_of_staff);
        Self {
            actor: Author::of(&entry.user, if is_of_staff { "" } else { &entry.details }),
            target: target.map(|(name, id, _)| Target {
                kind: TargetKind::Member,
                id: id.to_string(),
                name: name.to_string(),
            }),
            channel_id: channel_in(&entry.details)
                .map(str::to_string)
                .or(entry.channel_id),
            role_ids: roles_of(entry.role_ids, &entry.details),
            said: Said::Line(entry.details),
            id: entry.id,
            at: entry.at,
            verb: entry.action,
            module: entry.module,
            event_type: entry.event_type,
            changes: Vec::new(),
            is_sensitive: entry.sensitive,
        }
    }

    pub fn of_change(row: audit_event::Model) -> Self {
        let (verb, module) = match row.event_type.as_str() {
            "MESSAGE_UPDATE" => ("audit_type_message_update", "lgj_preset_messages"),
            "MEMBER_UPDATE" => ("audit_type_member_update", "lgj_preset_members"),
            "ROLE_UPDATE" => ("audit_type_role_update", "lgj_preset_roles"),
            "CHANNEL_UPDATE" => ("audit_type_channel_update", "lgj_preset_channels"),
            _ => (
                "audit_type_channel_permissions_update",
                "lgj_preset_channels",
            ),
        };
        let kept: Vec<KeptChange> = serde_json::from_value(row.changes).unwrap_or_default();
        let reason = row.reason.filter(|reason| !reason.is_empty());
        let mut short: Vec<&str> = kept.iter().map(|change| change.label.as_str()).collect();
        short.extend(reason.as_deref());
        short.retain(|said| !said.is_empty());
        let short = short.join(" · ");
        let mut changes: Vec<Change> = kept.into_iter().map(Change::of).collect();
        if let Some(reason) = reason {
            changes.push(Change {
                key: text("audit_reason"),
                values: ChangedValues::Lines(vec![ChangedLine::same(reason)]),
            });
        }
        let executor = row.executor_name.filter(|name| !name.is_empty());
        let name = row.target_name.filter(|name| !name.is_empty());
        Self {
            id: row.id,
            at: row.created_at.and_utc(),
            actor: Author {
                name: executor.unwrap_or_else(|| text("audit_unknown_executor")),
                id: row.executor_id,
            },
            verb: text(verb),
            target: Some(Target {
                kind: match row.target_type.as_str() {
                    "MEMBER" => TargetKind::Member,
                    "ROLE" => TargetKind::Role,
                    "CHANNEL" => TargetKind::Channel,
                    _ => TargetKind::Other,
                },
                name: name.unwrap_or_else(|| row.target_id.clone()),
                id: row.target_id,
            }),
            said: Said::Text {
                short,
                whole: String::new(),
            },
            module: text(module),
            event_type: row.event_type,
            channel_id: row.channel_id,
            role_ids: Vec::new(),
            changes,
            is_sensitive: false,
        }
    }

    /// `name`: of the member, when they are known.
    pub fn of_automod(row: discord_auto_mod_event::Model, name: Option<&str>) -> Self {
        let verb = match row.action.as_str() {
            "BLOCK" => "dam_action_block",
            "TIMEOUT" => "dam_action_timeout",
            _ => "dam_action_alert",
        };
        let either = |first: &Option<String>, second: &Option<String>| {
            first
                .as_ref()
                .or(second.as_ref())
                .cloned()
                .unwrap_or_default()
        };
        Self {
            id: row.id,
            at: row.created_at.and_utc(),
            actor: Author {
                name: name.unwrap_or(&row.user_id).to_string(),
                id: Some(row.user_id),
            },
            verb: text(verb),
            target: None,
            said: Said::Text {
                short: either(&row.keyword, &row.content),
                whole: either(&row.content, &row.keyword),
            },
            module: row.rule_name,
            event_type: row.action,
            channel_id: row.channel_id,
            role_ids: Vec::new(),
            changes: Vec::new(),
            is_sensitive: false,
        }
    }

    /// Of the same person as `other`.
    pub fn is_by_same(&self, other: &Self) -> bool {
        self.person() == other.person()
    }

    /// Who did it: their identifier, else their name.
    pub fn person(&self) -> &str {
        self.actor.id.as_deref().unwrap_or(&self.actor.name)
    }

    /// The members it names, by their identifier.
    pub fn members(&self) -> impl Iterator<Item = &str> {
        let target = self.target.as_ref();
        let target = target.filter(|target| target.kind == TargetKind::Member);
        let line = match &self.said {
            Said::Line(line) => line.as_str(),
            Said::Text { .. } => "",
        };
        self.actor
            .id
            .as_deref()
            .into_iter()
            .chain(target.map(|target| target.id.as_str()))
            .chain(ids_in(line))
    }

    /// On one line, without the member and the channel shown beside it.
    pub fn detail(&self, names: &Names) -> String {
        let line = match &self.said {
            Said::Text { short, .. } => return short.clone(),
            Said::Line(line) => line,
        };
        let rest = leading_member(line).map_or(line.as_str(), |(.., rest)| rest);
        let parts: Vec<String> = rest
            .split('|')
            .filter(|part| channel_of_field(part).is_none())
            .map(|part| names.text(part).trim().to_string())
            .filter(|part| !part.is_empty())
            .collect();
        parts.join(" · ")
    }

    /// Whether the words searched are in what the list shows.
    pub fn says(&self, searched: &str) -> bool {
        let target = self.target.as_ref().map_or("", |target| &target.name);
        let short = match &self.said {
            Said::Text { short, .. } => short,
            Said::Line(line) => line,
        };
        // As written, and as shown.
        let [verb, module] = [&self.verb, &self.module].map(|written| translated(written));
        let written = [&self.actor.name, &self.verb, target, short, &self.module];
        [&written.join(" "), &verb, &module]
            .map(String::as_str)
            .join(" ")
            .to_lowercase()
            .contains(&searched.to_lowercase())
    }
}

/// Those the journal knows for a grade, then those its text mentions.
fn roles_of(known: Vec<String>, details: &str) -> Vec<String> {
    let mut ids = known;
    for (_, after) in details
        .match_indices("<@&")
        .map(|(at, sign)| details.split_at(at + sign.len()))
    {
        let id = after.split('>').next().unwrap_or_default();
        if is_discord_id(id) && !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
    ids
}
