//! What the member may do on the planning.
use super::{MEETINGS, MODULE};
use crate::answer::Absence;
use pages_core::dashboard::{layout::page_frame::Overview, shared::page::member_visit::Visit};

/// What the member may do here.
pub(super) struct Rights {
    pub(super) settings: bool,
    pub(super) manages_meetings: bool,
    pub(super) moderates_meetings: bool,
    moderates_absences: bool,
    pub(super) creates_calls: bool,
    pub(super) creates_events: bool,
    pub(super) user_id: String,
}

impl Rights {
    pub(super) fn of(visit: &Visit, state: &Overview, creates_calls: bool) -> Self {
        let settings = visit.member.access.can_manage_settings();
        let manages_meetings = settings || state.may_configure(MEETINGS);
        Self {
            settings,
            manages_meetings,
            moderates_meetings: manages_meetings || state.may_moderate(MEETINGS),
            moderates_absences: settings
                || state.may_configure(MODULE)
                || state.may_moderate(MODULE),
            creates_calls,
            creates_events: settings && state.may_view("events"),
            user_id: visit.member.session.user_id.clone(),
        }
    }

    /// Whether the member may accept or refuse it: a moderator, or the superior
    /// it was sent to.
    pub(super) fn decides(&self, absence: &Absence) -> bool {
        let is_new = absence.status == "PENDING";
        let is_open = is_new || absence.status == "ACKNOWLEDGED";
        (self.moderates_absences && is_open)
            || (is_new && absence.superior_user_id.as_deref() == Some(&self.user_id))
    }
}
