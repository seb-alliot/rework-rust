//! The emergency accesses of the cell, the newest first: who asked, why, what
//! was answered, and who may cut one short.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::borrow::Cow;

use super::subject_of;
use crate::saved::{EmergencyAccess, Status};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use named_members::Identity;
use tools::writing::translated_texts::{date_and_time, text, text_with};

/// As `wb_access_log` of `components/wellbeing/access_log.html` takes it.
#[derive(Serialize)]
pub struct AccessLog<'a> {
    accesses: Vec<Access<'a>>,
}

#[derive(Serialize)]
struct Access<'a> {
    id: &'a str,
    actor: &'a str,
    reason: &'a str,
    /// The only member whose cases it opens.
    subject: Option<ShownMember>,
    status: Cow<'a, str>,
    /// The tone of the `badge` of the status.
    tone: &'static str,
    asked: String,
    /// `own` for the member's access, `other` for one they may revoke.
    ends: Option<&'static str>,
    /// Who cut it short, and when.
    ended: Option<String>,
}

impl<'a> AccessLog<'a> {
    /// `named`: the members the accesses are limited to, as the bot knows them.
    pub fn of(
        accesses: &'a [EmergencyAccess],
        status: &Status,
        viewer: &str,
        files: &MemberFiles<'_>,
        named: &HashMap<String, Identity>,
        zone: &Tz,
        now: &DateTime<Utc>,
    ) -> Self {
        // The cell and the owner also end the access of someone else.
        let ends_others = status.is_team_member || status.can_configure;
        let access =
            |access: &'a EmergencyAccess| {
                let is_own = access.actor_id == viewer;
                let is_running = access.status == "APPROVED" && access.expires_at > *now;
                let (status, tone) = match access.status.as_str() {
                    "PENDING" => (text("wb_log_status_PENDING").into(), "warning"),
                    "APPROVED" => (text("wb_log_status_APPROVED").into(), "success"),
                    "REJECTED" => (text("wb_log_status_REJECTED").into(), "danger"),
                    "ENDED" => (text("wb_log_status_ENDED").into(), "neutral"),
                    other => (Cow::Borrowed(other), "neutral"),
                };
                Access {
                    id: &access.id,
                    actor: &access.actor_name,
                    reason: &access.reason,
                    subject: subject_of(access, files, named),
                    status,
                    tone,
                    asked: date_and_time(&access.created_at, zone),
                    ends: match (is_running, is_own) {
                        (true, true) => Some("own"),
                        (true, false) if ends_others => Some("other"),
                        _ => None,
                    },
                    ended: access.ended_by_name.as_deref().zip(access.ended_at).map(
                        |(name, date)| {
                            text_with(
                                "wb_bg_ended_by",
                                &[("name", name), ("date", &date_and_time(&date, zone))],
                            )
                        },
                    ),
                }
            };
        Self {
            accesses: accesses.iter().map(access).collect(),
        }
    }
}
