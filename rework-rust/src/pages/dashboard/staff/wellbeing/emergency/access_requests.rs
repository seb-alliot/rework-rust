//! The emergency accesses that wait for a second person: who asks, why, and
//! what the member may answer.
use runique::prelude::*;

use crate::saved::EmergencyAccess;
use pages_core::dashboard::shared::{
    forms::form_choices::Identity,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::text_with,
};

/// As `wb_access_requests` of `components/wellbeing/access_requests.html`
/// takes it.
#[derive(Serialize)]
pub struct AccessRequest {
    id: String,
    title: String,
    reason: String,
    /// The only member whose cases it would open.
    subject: Option<ShownMember>,
    /// The member's own: someone else answers it, they may only take it back.
    is_own: bool,
}

/// `named`: the members the accesses are limited to, as the bot knows them.
pub fn waiting(
    accesses: &[EmergencyAccess],
    viewer: &str,
    files: &MemberFiles<'_>,
    named: &HashMap<String, Identity>,
    now: &DateTime<Utc>,
) -> Vec<AccessRequest> {
    accesses
        .iter()
        .filter(|access| access.is_waiting(now))
        .map(|access| AccessRequest {
            id: access.id.clone(),
            title: text_with("wb_pending_by", &[("name", &access.actor_name)]),
            reason: access.reason.clone(),
            subject: access.subject_user_id.as_deref().map(|id| {
                let known = named.get(id);
                files.show(
                    id,
                    known.map(|member| member.display_name.as_str()),
                    known.and_then(|member| member.avatar_url.as_deref()),
                )
            }),
            is_own: access.actor_id == viewer,
        })
        .collect()
}
