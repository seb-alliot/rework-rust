//! Who can't come back in the staff, why, and until when.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::staff_management::{
    Staff,
    dates::{from_now, precisely},
};
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::text_with,
};

/// As `components/staff/blacklist.html` takes it.
#[derive(Serialize)]
pub struct Blacklist {
    /// Whether the member lifts them.
    lifts: bool,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    member: ShownMember,
    handle: String,
    reason: String,
    until: Option<Until>,
    is_permanent: bool,
}

#[derive(Serialize)]
struct Until {
    label: String,
    date: String,
}

impl Blacklist {
    pub fn of(staff: &Staff, files: &MemberFiles, zone: &Tz) -> Self {
        let rows = staff.members.iter().filter_map(|member| {
            let entry = member.blacklist_entries.first()?;
            let username = member.username.as_deref().filter(|name| !name.is_empty());
            Some(Row {
                member: files.show(
                    &member.user_id,
                    Some(&member.name()),
                    member.avatar_url.as_deref(),
                ),
                handle: format!("@{}", username.unwrap_or(&member.user_id)),
                reason: entry.reason.clone().unwrap_or_else(|| "-".to_string()),
                until: entry.end_date.map(|end| Until {
                    label: text_with("sx_expires", &[("when", &from_now(&end, zone))]),
                    date: precisely(&end, zone),
                }),
                // Kept from who doesn't see the discipline, as the reason is.
                is_permanent: entry.end_date.is_none() && entry.reason.is_some(),
            })
        });
        Self {
            lifts: staff.rights.deletes_discipline,
            rows: rows.collect(),
        }
    }
}
