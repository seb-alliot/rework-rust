//! The emergency accesses.
pub(super) mod access_log;
pub(super) mod access_requests;

use runique::prelude::HashMap;

use crate::saved::EmergencyAccess;
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use named_members::Identity;

/// The only member whose cases the access opens, if any.
fn subject_of(
    access: &EmergencyAccess,
    files: &MemberFiles<'_>,
    named: &HashMap<String, Identity>,
) -> Option<ShownMember> {
    let id = access.subject_user_id.as_deref()?;
    let known = named.get(id);
    Some(files.show(
        id,
        known.map(|member| member.display_name.as_str()),
        known.and_then(|member| member.avatar_url.as_deref()),
    ))
}
