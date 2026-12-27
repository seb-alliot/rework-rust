//! The emergency accesses that wait for a second person: who asks, why, and
//! what the member may answer.
use runique::prelude::*;

use super::subject_of;
use crate::saved::EmergencyAccess;
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use named_members::Identity;
use tools::writing::translated_texts::text_with;

/// As `wb_access_requests` of `components/wellbeing/access_requests.html`
/// takes it.
#[derive(Serialize)]
pub struct AccessRequest<'a> {
    id: &'a str,
    title: String,
    reason: &'a str,
    /// The only member whose cases it would open.
    subject: Option<ShownMember>,
    /// The member's own: someone else answers it, they may only take it back.
    is_own: bool,
}

/// `named`: the members the accesses are limited to, as the bot knows them.
pub fn waiting<'a>(
    accesses: &'a [EmergencyAccess],
    viewer: &str,
    files: &MemberFiles<'_>,
    named: &HashMap<String, Identity>,
    now: &DateTime<Utc>,
) -> Vec<AccessRequest<'a>> {
    accesses
        .iter()
        .filter(|access| access.is_waiting(now))
        .map(|access| AccessRequest {
            id: &access.id,
            title: text_with("wb_pending_by", &[("name", &access.actor_name)]),
            reason: &access.reason,
            subject: subject_of(access, files, named),
            is_own: access.actor_id == viewer,
        })
        .collect()
}
