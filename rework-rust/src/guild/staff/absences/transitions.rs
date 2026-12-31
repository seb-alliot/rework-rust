//! What an absence accepted, or ended, means for the automations of the server.
// Bot: absenceTransitions.ts and staffLeadershipService.ts, `publishAbsenceTransition`.
use base_bot::told::business_events::{BusinessEvent, announce};
use base_writing::format::iso_date;
use entities_team::staff_absence::{AbsenceStatus, Model};

/// Tells the automations when the absence of `user_id` starts or stops counting. `before`:
/// its status until now, `None` for a new one.
pub(super) fn publish(absence: &Model, user_id: &str, before: Option<&AbsenceStatus>) {
    use AbsenceStatus::{Acknowledged, Approved, Canceled, Ended, Pending};

    let is_accepted = |status: &AbsenceStatus| matches!(status, Acknowledged | Approved);
    let is_closed = matches!(absence.status, Canceled | Ended);
    let (absence_id, user_id) = (absence.id.clone(), user_id.to_string());
    let (absence_type, reason) = (absence.kind.clone(), absence.reason.clone());
    let event = if is_accepted(&absence.status) && before.is_none_or(|before| *before == Pending) {
        BusinessEvent::AbsenceApproved {
            absence_id,
            user_id,
            absence_type,
            reason,
            start_date: iso_date(&absence.start_date),
            end_date: absence.end_date.as_ref().map(iso_date),
        }
    } else if is_closed && before.is_some_and(is_accepted) {
        BusinessEvent::AbsenceEnded {
            absence_id,
            user_id,
            absence_type,
            reason,
        }
    } else {
        return;
    };
    announce(&absence.guild_id, &event);
}
