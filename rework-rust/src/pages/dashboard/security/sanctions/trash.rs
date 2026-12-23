//! The sanctions deleted, kept a while to be restored: `DeletedSanctions.svelte`,
//! for the administrators alone.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::labels::{duration_label, type_label};
use crate::guild::moderation::deleted_sanctions;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    translated_texts::{date_and_time, text_with},
};

/// `/sanctions/deleted`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    items: Vec<Deletion>,
    retention_days: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deletion {
    id: String,
    snapshot: Snapshot,
    #[serde(default)]
    report_ids: Vec<String>,
    #[serde(default)]
    evidence_file_ids: Vec<String>,
    deleted_by_tag: Option<String>,
    deleted_by_user_id: String,
    deleted_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    #[serde(rename = "type")]
    kind: String,
    target_tag: Option<String>,
    target_user_id: String,
    moderator_tag: Option<String>,
    #[serde(default)]
    reason: String,
    duration_seconds: Option<i64>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Trash {
    hint: String,
    items: Vec<Deleted>,
}

#[derive(Serialize)]
struct Deleted {
    id: String,
    title: String,
    by: String,
    reason: String,
    moderator: String,
    duration: String,
    created: String,
    attached: String,
}

impl Trash {
    pub async fn ask(visit: &Visit, zone: &Tz) -> Option<Self> {
        let answer = read_answer::<Answer>(deleted_sanctions::read(
            visit.engine(),
            visit.member.clone(),
        ))
        .await?;
        Some(Self {
            hint: text_with(
                "sc_trash_hint",
                &[("days", &answer.retention_days.unwrap_or(90).to_string())],
            ),
            items: answer
                .items
                .into_iter()
                .map(|item| Deleted {
                    title: format!(
                        "{} · {}",
                        type_label(&item.snapshot.kind, None),
                        item.snapshot
                            .target_tag
                            .clone()
                            .unwrap_or_else(|| item.snapshot.target_user_id.clone())
                    ),
                    by: text_with(
                        "sc_trash_by",
                        &[
                            (
                                "name",
                                item.deleted_by_tag
                                    .as_deref()
                                    .unwrap_or(&item.deleted_by_user_id),
                            ),
                            ("date", &date_and_time(&item.deleted_at, zone)),
                        ],
                    ),
                    reason: item.snapshot.reason,
                    moderator: item
                        .snapshot
                        .moderator_tag
                        .unwrap_or_else(|| "—".to_string()),
                    duration: duration_label(item.snapshot.duration_seconds),
                    created: date_and_time(&item.snapshot.created_at, zone),
                    attached: text_with(
                        "sc_trash_attached_value",
                        &[
                            ("reports", &item.report_ids.len().to_string()),
                            ("files", &item.evidence_file_ids.len().to_string()),
                        ],
                    ),
                    id: item.id,
                })
                .collect(),
        })
    }
}
