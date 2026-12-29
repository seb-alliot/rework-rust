//! What the features of a bot leave on a server that uses them: a channel, a category, a
//! family of roles. MEE6 may be there for the arrivals only.
use runique::prelude::*;

use crate::patterns::{
    ARRIVALS_OF_KOYA, LEVEL_ROLE, LOGS_OF_BOUNSBOT, LOGS_OF_DYNO, LOGS_OF_RAIDPROTECT, OPEN_TICKET,
    RANKS, ROLES, TICKETS,
};

pub(super) struct Trace {
    pub feature: &'static str,
    pub place: Place,
    pub pattern: &'static LazyLock<Regex>,
    /// What it proves: the key of a text.
    pub said: &'static str,
}

pub(super) enum Place {
    Channel,
    Category,
    Role,
}

pub(super) static LEVEL_ROLES: Trace = Trace {
    feature: "leveling",
    place: Place::Role,
    pattern: &LEVEL_ROLE,
    said: "api.migration_trace_level_roles",
};
pub(super) static LEVEL_CHANNEL: Trace = Trace {
    feature: "leveling",
    place: Place::Channel,
    pattern: &RANKS,
    said: "api.migration_trace_level_channel",
};
pub(super) static LOG_CHANNEL: Trace = Trace {
    feature: "logs",
    place: Place::Channel,
    pattern: &LOGS_OF_DYNO,
    said: "api.migration_trace_log_channel",
};
pub(super) static ROLE_CHANNEL: Trace = Trace {
    feature: "reactionRoles",
    place: Place::Channel,
    pattern: &ROLES,
    said: "api.migration_trace_role_channel",
};
pub(super) static TICKET_CATEGORY: Trace = Trace {
    feature: "tickets",
    place: Place::Category,
    pattern: &TICKETS,
    said: "api.migration_trace_ticket_category",
};
pub(super) static OPEN_TICKETS: Trace = Trace {
    feature: "tickets",
    place: Place::Channel,
    pattern: &OPEN_TICKET,
    said: "api.migration_trace_open_tickets",
};
pub(super) static WELCOME_CHANNEL: Trace = Trace {
    feature: "welcome",
    place: Place::Channel,
    pattern: &ARRIVALS_OF_KOYA,
    said: "api.migration_trace_welcome_channel",
};
pub(super) static JOURNAL_CHANNEL: Trace = Trace {
    feature: "logs",
    place: Place::Channel,
    pattern: &LOGS_OF_BOUNSBOT,
    said: "api.migration_trace_journal_channel",
};
pub(super) static JOURNAL_CHANNEL_OF_RAIDPROTECT: Trace = Trace {
    feature: "logs",
    place: Place::Channel,
    pattern: &LOGS_OF_RAIDPROTECT,
    said: "api.migration_trace_journal_channel",
};
