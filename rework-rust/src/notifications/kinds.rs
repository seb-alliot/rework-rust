//! The kinds of notifications sent from here (`NOTIFICATION_KINDS` of
//! `packages/contracts`), and how serious one is.

/// A kind of notification and its family (`NOTIFICATION_KINDS` of
/// `packages/contracts`).
pub struct Kind {
    pub name: &'static str,
    pub(crate) category: &'static str,
    /// About the member themselves: sent whatever they chose for the family.
    pub(crate) mandatory: bool,
    /// Leaves at once, neither grouped nor kept for the daily summary.
    pub(crate) urgent: bool,
    /// Its page of the dashboard is open to a moderator who isn't in the staff.
    pub(crate) opens_to_all: bool,
}

impl Kind {
    const fn new(name: &'static str, category: &'static str) -> Self {
        Self {
            name,
            category,
            mandatory: false,
            urgent: false,
            opens_to_all: false,
        }
    }

    const fn mandatory(self) -> Self {
        Self {
            mandatory: true,
            ..self
        }
    }

    const fn urgent(self) -> Self {
        Self {
            urgent: true,
            ..self
        }
    }

    const fn opens_to_all(self) -> Self {
        Self {
            opens_to_all: true,
            ..self
        }
    }
}

/// How a notification shows: its colour and its emoji.
#[derive(Clone, Copy)]
pub enum Severity {
    Info,
    Success,
    Warning,
    Error,
    /// The safety of the server is at stake.
    Critical,
}

impl Severity {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "SUCCESS",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Critical => "CRITICAL",
        }
    }
}

const STAFF: &str = "staff";
const PLANNING: &str = "planning";
const RECRUITMENT: &str = "recruitment";
const SECURITY: &str = "security";
const MODERATION: &str = "moderation";
const TICKETS: &str = "tickets";
const COMMUNITY: &str = "community";
const SYSTEM: &str = "system";

pub const GRADE_CHANGED: Kind = Kind::new("staff.grade_changed", STAFF).mandatory();
pub const SUSPENSION_CHANGED: Kind = Kind::new("staff.suspension_changed", STAFF)
    .mandatory()
    .urgent();
pub const WARNING_RECEIVED: Kind = Kind::new("staff.warning_received", STAFF).mandatory();
pub const WARNING_ISSUED: Kind = Kind::new("staff.warning_issued", STAFF);
pub const BLACKLISTED: Kind = Kind::new("staff.blacklisted", STAFF).mandatory();
pub const TESTING_STARTED: Kind = Kind::new("staff.testing_started", STAFF).mandatory();
pub const TESTING_ENDED: Kind = Kind::new("staff.testing_ended", STAFF).mandatory();
pub const MENTOR_ASSIGNED: Kind = Kind::new("staff.mentor_assigned", STAFF);
pub const MENTOR_REPORT: Kind = Kind::new("staff.mentor_report", STAFF);
pub const MANAGER_NOTE: Kind = Kind::new("staff.manager_note", STAFF);
pub const POLL_CREATED: Kind = Kind::new("staff.poll_created", STAFF);
pub const NEWS_PUBLISHED: Kind = Kind::new("staff.news_published", STAFF);
pub const RESIGNATION_REQUESTED: Kind = Kind::new("staff.resignation_requested", STAFF);
pub const RESIGNATION_DECIDED: Kind = Kind::new("staff.resignation_decided", STAFF).mandatory();
pub const STAFF_SERVER_INVITE: Kind = Kind::new("staff.staff_server_invite", STAFF).mandatory();

pub const TASK_ASSIGNED: Kind = Kind::new("planning.task_assigned", PLANNING);
pub const ABSENCE_PENDING: Kind = Kind::new("planning.absence_pending", PLANNING);
pub const ABSENCE_REQUESTED: Kind = Kind::new("planning.absence_requested", PLANNING);
pub const ABSENCE_DECIDED: Kind = Kind::new("planning.absence_decided", PLANNING).mandatory();
pub const MEETING_SCHEDULED: Kind = Kind::new("planning.meeting_scheduled", PLANNING);
pub const MEETING_STARTED: Kind = Kind::new("planning.meeting_started", PLANNING).urgent();
pub const MEETING_ENDED: Kind = Kind::new("planning.meeting_ended", PLANNING);
pub const CALL_SCHEDULED: Kind = Kind::new("planning.call_scheduled", PLANNING);
pub const DATE_POLL: Kind = Kind::new("planning.date_poll", PLANNING);
pub const CALL_STARTED: Kind = Kind::new("planning.call_started", PLANNING).urgent();
pub const REMINDER: Kind = Kind::new("planning.reminder", PLANNING)
    .mandatory()
    .urgent();

pub const APPLICATION_RECEIVED: Kind = Kind::new("recruitment.application_received", RECRUITMENT);
pub const APPLICATION_ACCEPTED: Kind =
    Kind::new("recruitment.application_accepted", RECRUITMENT).mandatory();
pub const APPLICATION_REJECTED: Kind =
    Kind::new("recruitment.application_rejected", RECRUITMENT).mandatory();
pub const RECRUIT_PROMOTED: Kind = Kind::new("recruitment.promoted", RECRUITMENT).mandatory();
pub const TUTOR_ASSIGNED: Kind = Kind::new("recruitment.tutor_assigned", RECRUITMENT);

pub const TICKET_UPDATE: Kind = Kind::new("tickets.update", TICKETS).mandatory();
pub const TICKET_STAFF_REMINDER: Kind = Kind::new("tickets.staff_reminder", TICKETS);

pub const ACCOUNTS_LINKED: Kind = Kind::new("security.alt_linked", SECURITY).mandatory();
pub const ACCOUNTS_UNLINKED: Kind = Kind::new("security.alt_unlinked", SECURITY).mandatory();
pub const ACCOUNTS_DETECTED: Kind = Kind::new("security.alt_detected", SECURITY).urgent();
pub const VERIFICATION_NOTICE: Kind =
    Kind::new("security.verification_notice", SECURITY).mandatory();
pub const VERIFICATION_UNDELIVERED: Kind = Kind::new("security.verification_undelivered", SECURITY);
pub const JOIN_BLOCKED: Kind = Kind::new("security.join_blocked", SECURITY).mandatory();
pub const INVITATION_UPDATED: Kind = Kind::new("security.invite_update", SECURITY);
pub const ADMIN_LOCK: Kind = Kind::new("security.admin_lock", SECURITY)
    .mandatory()
    .urgent();

pub const SANCTION_APPLIED: Kind = Kind::new("moderation.sanction_applied", MODERATION);
pub const SANCTION_REPORT_REQUIRED: Kind =
    Kind::new("moderation.sanction_report_required", MODERATION).opens_to_all();
/// The same, asked for again.
pub const SANCTION_REPORT_OVERDUE: Kind =
    Kind::new("moderation.sanction_report_overdue", MODERATION).opens_to_all();
/// For the managers: it never came.
pub const SANCTION_REPORT_MISSING: Kind =
    Kind::new("moderation.sanction_report_missing", MODERATION);
pub const MEMBER_WARNED: Kind = Kind::new("moderation.warning_received", MODERATION).mandatory();
pub const SANCTION_NOTICE: Kind = Kind::new("moderation.sanction_notice", MODERATION).mandatory();
pub const APPEAL_UPDATED: Kind = Kind::new("moderation.appeal_update", MODERATION).mandatory();
pub const SANCTION_CONTESTED: Kind = Kind::new("moderation.sanction_contested", MODERATION);
/// A report they sent was dealt with.
pub const REPORT_UPDATED: Kind = Kind::new("moderation.report_update", MODERATION).mandatory();

pub const LEVEL_UP: Kind = Kind::new("community.level_up", COMMUNITY);
/// Something happened on the website of a server.
pub const SITE_ACTIVITY: Kind = Kind::new("community.site", COMMUNITY);
/// The teams of an event: an invitation, and what became of it.
pub const EVENT_TEAM: Kind = Kind::new("community.event_team", COMMUNITY);
/// What the staff decides on an order of the shop.
pub const SHOP: Kind = Kind::new("community.shop", COMMUNITY);

/// A button of a menu of roles can't give its role any more.
pub const REACTION_ROLE_BLOCKED: Kind = Kind::new("system.reaction_role_blocked", SYSTEM);
/// The message of a menu of roles was deleted.
pub const REACTION_ROLE_MESSAGE_DELETED: Kind =
    Kind::new("system.reaction_role_message_deleted", SYSTEM);
/// An automation just broke.
pub const WORKFLOW_FAILED: Kind = Kind::new("system.workflow_failed", SYSTEM);
