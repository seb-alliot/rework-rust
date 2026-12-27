//! How the channel is set: the tab « Config », with who may what there and the last
//! changes made to it.
use runique::prelude::*;

use super::{
    Opened,
    answer::{Channel, Overwrite},
    auto_clean::{self, AutoClean},
};
use server_analytics_frame::drawing::sheet_parts::Fact;
use tools::writing::{
    local_dates::LocalDate,
    translated_texts::{text, text_with},
};

const BITS_PER_KILOBIT: f64 = 1000.0;

#[derive(Serialize)]
pub struct SettingsTab {
    facts: Vec<Fact>,
    topic: Option<String>,
    roles: Vec<Role>,
    /// For the administrators, on a channel still there that isn't a thread.
    clean: Option<AutoClean>,
    changes: Vec<Change>,
}

#[derive(Serialize)]
struct Role {
    name: String,
    color: String,
    allowed: i64,
    denied: i64,
}

#[derive(Serialize)]
struct Change {
    kind: String,
    date: LocalDate,
    detail: String,
}

impl SettingsTab {
    pub async fn of(opened: &Opened<'_>) -> Self {
        let channel = opened.answer.channel.as_ref();
        let or_none = |value: Option<String>| value.unwrap_or_else(|| "–".to_string());
        let is_nsfw = channel.is_some_and(|channel| channel.nsfw);
        let mut facts = vec![
            Fact::new("chd_meta_id", opened.id.to_string()),
            Fact::new(
                "chd_meta_type",
                or_none(channel.map(|channel| channel.kind.clone())),
            ),
            Fact::new(
                "chd_meta_category",
                or_none(channel.and_then(|channel| channel.category_name.clone())),
            ),
            Fact::new(
                "chd_meta_position",
                or_none(
                    channel
                        .and_then(|channel| channel.position)
                        .map(|position| position.to_string()),
                ),
            ),
            Fact::dated(
                "chd_meta_created",
                opened.day(channel.and_then(|channel| channel.created_at.as_ref())),
            ),
            Fact::new("chd_meta_slowmode", opened.slowmode()),
            Fact::new(
                "chd_meta_nsfw",
                text(if is_nsfw { "chd_yes" } else { "chd_no" }),
            )
            .alerting(is_nsfw),
        ];
        facts.extend(channel.into_iter().flat_map(voice_facts));
        let clean = match channel {
            Some(channel) if channel.kind != "thread" => {
                auto_clean::load(opened.visit, opened.id, opened.zone).await
            }
            _ => None,
        };
        Self {
            facts,
            clean,
            topic: channel
                .and_then(|channel| channel.topic.clone())
                .filter(|topic| !topic.is_empty()),
            roles: channel
                .into_iter()
                .flat_map(|channel| &channel.role_overwrites)
                .map(Role::of)
                .collect(),
            changes: opened
                .answer
                .audit_trail
                .iter()
                .map(|change| {
                    let author = change.executor_name.clone();
                    let author = author.unwrap_or_else(|| text("chd_unknown"));
                    let by = text_with("chd_audit_by", &[("author", &author)]);
                    let fields = change.fields();
                    Change {
                        kind: change.event_type.clone(),
                        date: opened.moment(change.created_at.as_ref()),
                        detail: if fields.is_empty() {
                            by
                        } else {
                            format!("{by} · {fields}")
                        },
                    }
                })
                .collect(),
        }
    }
}

/// What only a voice channel has.
fn voice_facts(channel: &Channel) -> Vec<Fact> {
    let Some(bitrate) = channel.bitrate.filter(|bitrate| *bitrate > 0.0) else {
        return Vec::new();
    };
    let limit = channel.user_limit.filter(|limit| *limit > 0);
    vec![
        Fact::new(
            "chd_meta_bitrate",
            format!("{} kbps", (bitrate / BITS_PER_KILOBIT).round()),
        ),
        Fact::new(
            "chd_meta_user_limit",
            limit.map_or_else(|| text("chd_unlimited"), |limit| limit.to_string()),
        ),
    ]
}

impl Role {
    fn of(overwrite: &Overwrite) -> Self {
        Self {
            name: if overwrite.is_everyone {
                "@everyone".to_string()
            } else {
                overwrite.name.clone()
            },
            color: overwrite
                .color
                .clone()
                .unwrap_or_else(|| "var(--primary-color)".to_string()),
            allowed: overwrite.allow,
            denied: overwrite.deny,
        }
    }
}
