//! The emergency accesses of the cell, the newest first: who asked, why, what
//! was answered, and who may cut one short.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::saved::{EmergencyAccess, Status};
use pages_core::dashboard::shared::{
    forms::form_choices::Identity,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{date_and_time, text, text_with},
};

/// As `wb_access_log` of `components/wellbeing/access_log.html` takes it.
#[derive(Serialize)]
pub struct AccessLog {
    accesses: Vec<Access>,
}

#[derive(Serialize)]
struct Access {
    id: String,
    actor: String,
    reason: String,
    /// The only member whose cases it opens.
    subject: Option<ShownMember>,
    status: String,
    /// The tone of the `badge` of the status.
    tone: &'static str,
    asked: String,
    /// `own` for the member's access, `other` for one they may revoke.
    ends: Option<&'static str>,
    /// Who cut it short, and when.
    ended: Option<String>,
}

impl AccessLog {
    /// `named`: the members the accesses are limited to, as the bot knows them.
    pub fn of(
        accesses: &[EmergencyAccess],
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
            |access: &EmergencyAccess| {
                let is_own = access.actor_id == viewer;
                let is_running = access.status == "APPROVED" && access.expires_at > *now;
                let (status, tone) = match access.status.as_str() {
                    "PENDING" => (text("wb_log_status_PENDING"), "warning"),
                    "APPROVED" => (text("wb_log_status_APPROVED"), "success"),
                    "REJECTED" => (text("wb_log_status_REJECTED"), "danger"),
                    "ENDED" => (text("wb_log_status_ENDED"), "neutral"),
                    other => (other.to_string(), "neutral"),
                };
                Access {
                    id: access.id.clone(),
                    actor: access.actor_name.clone(),
                    reason: access.reason.clone(),
                    subject: access.subject_user_id.as_deref().map(|id| {
                        let known = named.get(id);
                        files.show(
                            id,
                            known.map(|member| member.display_name.as_str()),
                            known.and_then(|member| member.avatar_url.as_deref()),
                        )
                    }),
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
