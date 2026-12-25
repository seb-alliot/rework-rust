//! `POST /dashboard/{guild_id}/tickets/inbox/{ticket_id}/priority`: how urgent a ticket
//! is. `guild::tickets::priority_and_tags` saves it, and holds its own route to the same
//! list.
use runique::{prelude::*, translation::t};

use entities_support::ticket;
use form_shared::{leave_labels_to_page, settings_parts::field_text};

const PRIORITY: &str = "priority";

#[form(schema = ticket, fields = [priority])]
pub struct Priority;

/// One of the priorities of a ticket.
pub struct KnownPriority {
    pub value: &'static str,
    label: &'static str,
    /// Its name in the journal.
    pub journal_name: &'static str,
}

static PRIORITIES: [KnownPriority; 4] = [
    KnownPriority {
        value: "LOW",
        label: "dashboard.th_priority_low",
        journal_name: "basse",
    },
    KnownPriority {
        value: "NORMAL",
        label: "dashboard.th_priority_normal",
        journal_name: "normale",
    },
    KnownPriority {
        value: "HIGH",
        label: "dashboard.th_priority_high",
        journal_name: "haute",
    },
    KnownPriority {
        value: "URGENT",
        label: "dashboard.th_priority_urgent",
        journal_name: "urgente",
    },
];

impl Priority {
    pub const NAME: &'static str = "ticket_priority";
    pub const UNKNOWN: &'static str = "api.ticket_priority_unknown";

    /// The priority called `value`.
    pub fn known(value: &str) -> Option<&'static KnownPriority> {
        PRIORITIES.iter().find(|known| known.value == value)
    }

    pub fn picked(&self) -> Option<&'static KnownPriority> {
        Self::known(field_text(self.forms(), PRIORITY))
    }
}

impl RuniqueForm for Priority {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        let priorities = PRIORITIES
            .iter()
            .map(|known| (known.value.to_string(), t(known.label).into_owned()))
            .collect();
        form.field_choices(PRIORITY, "", priorities);
        if let Some(priority) = form.field_mut(PRIORITY) {
            priority.set_required(true, Some(t(Self::UNKNOWN).as_ref()));
        }
        form.field_attr(PRIORITY, "class", "tp-select");
    }
}
