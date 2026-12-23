//! `/security/sanctions/admin-approval`: the permissions the bot held back,
//! waiting for an administrator, as `AdminLockRequests.svelte`. `?view=history`
//! shows those decided, `?request=` opens one.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::history::Asked;
use crate::guild::moderation::admin_lock;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    translated_texts::{date_and_time, text, text_with},
};

/// `/admin-lock`: its last 200.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    requests: Vec<Request>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    target_role_id: Option<String>,
    target_role_name: Option<String>,
    target_member_id: Option<String>,
    requested_by_user_id: String,
    requested_by_tag: Option<String>,
    #[serde(default)]
    requested_via: String,
    request_reason: Option<String>,
    decided_by_tag: Option<String>,
    decision_reason: Option<String>,
    decided_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Approvals {
    views: Vec<View>,
    is_queue: bool,
    requests: Vec<Shown>,
}

#[derive(Serialize)]
struct View {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    title: String,
    meta: String,
    status: String,
    tone: &'static str,
    href: String,
    is_open: bool,
    kind: String,
    target: String,
    requester: String,
    via: String,
    reason: Option<String>,
    is_pending: bool,
    decision: String,
    decision_by: Option<String>,
    decision_at: Option<String>,
    decision_reason: Option<String>,
}

impl Approvals {
    pub async fn ask(visit: &Visit, asked: &Asked, here: &str, zone: &Tz) -> Option<Self> {
        let requests = read_answer::<Answer>(async {
            admin_lock::read(
                visit.engine(),
                visit.member.clone(),
                query_in("/admin-lock")?,
            )
            .await
        })
        .await?
        .requests;
        let is_queue = asked.one("view") != Some("history");
        let opened = asked.one("request");
        let pending = requests
            .iter()
            .filter(|request| request.status == "PENDING")
            .count();
        let base = if is_queue {
            here.to_string()
        } else {
            format!("{here}?view=history")
        };
        let separator = if is_queue { '?' } else { '&' };
        Some(Self {
            views: vec![
                View {
                    label: text_with("e7_alr_tab_queue", &[("count", &pending.to_string())]),
                    href: here.to_string(),
                    active: is_queue,
                },
                View {
                    label: text("e7_alr_tab_history"),
                    href: format!("{here}?view=history"),
                    active: !is_queue,
                },
            ],
            is_queue,
            requests: requests
                .into_iter()
                .filter(|request| (request.status == "PENDING") == is_queue)
                .map(|request| {
                    let is_open = opened == Some(request.id.as_str());
                    let (status, tone) = status_of(&request.status);
                    let kind = type_label(&request.kind);
                    let target = target_of(&request);
                    let requester = requester_of(&request);
                    Shown {
                        title: format!("{kind} - {target}"),
                        meta: text_with(
                            "e7_alr_meta_created",
                            &[
                                ("date", &date_and_time(&request.created_at, zone)),
                                ("requester", &requester),
                                ("via", &request.requested_via),
                            ],
                        ),
                        href: if is_open {
                            base.clone()
                        } else {
                            format!(
                                "{base}{separator}request={}",
                                urlencoding::encode(&request.id)
                            )
                        },
                        decision: text_with("e7_alr_decision_label", &[("status", &status)]),
                        decision_by: request
                            .decided_by_tag
                            .as_ref()
                            .map(|tag| text_with("e7_alr_decision_by", &[("tag", tag)])),
                        decision_at: request.decided_at.as_ref().map(|at| {
                            text_with("e7_alr_decision_on", &[("date", &date_and_time(at, zone))])
                        }),
                        decision_reason: request
                            .decision_reason
                            .clone()
                            .filter(|reason| !reason.is_empty()),
                        reason: request
                            .request_reason
                            .clone()
                            .filter(|reason| !reason.is_empty()),
                        is_pending: request.status == "PENDING",
                        via: request.requested_via.clone(),
                        id: request.id,
                        status,
                        tone,
                        is_open,
                        kind,
                        target,
                        requester,
                    }
                })
                .collect(),
        })
    }
}

fn type_label(kind: &str) -> String {
    match kind {
        "ROLE_CREATE" => text("e7_alr_type_role_create"),
        "ROLE_PERMISSION_EDIT" => text("e7_alr_type_role_permission_edit"),
        "MEMBER_ROLE_GRANT" => text("e7_alr_type_member_role_grant"),
        other => other.to_string(),
    }
}

fn status_of(status: &str) -> (String, &'static str) {
    match status {
        "APPROVED" => (text("e7_alr_status_approved"), "success"),
        "REJECTED" => (text("e7_alr_status_rejected"), "error"),
        "EXPIRED" => (text("e7_alr_status_expired"), "dark"),
        _ => (text("e7_alr_status_pending"), "warning"),
    }
}

fn requester_of(request: &Request) -> String {
    if request.requested_by_user_id == "mcp" {
        return text("e7_alr_requester_mcp");
    }
    match &request.requested_by_tag {
        Some(tag) => format!("{tag} ({})", request.requested_by_user_id),
        None => request.requested_by_user_id.clone(),
    }
}

fn target_of(request: &Request) -> String {
    let role = request
        .target_role_name
        .as_deref()
        .or(request.target_role_id.as_deref())
        .unwrap_or_default();
    match request.kind.as_str() {
        "MEMBER_ROLE_GRANT" => text_with(
            "e7_alr_target_member_grant",
            &[
                ("role", role),
                (
                    "member",
                    request.target_member_id.as_deref().unwrap_or_default(),
                ),
            ],
        ),
        "ROLE_PERMISSION_EDIT" => text_with("e7_alr_target_permission_edit", &[("role", role)]),
        _ => text_with(
            "e7_alr_target_role_create",
            &[("role", request.target_role_name.as_deref().unwrap_or("?"))],
        ),
    }
}
