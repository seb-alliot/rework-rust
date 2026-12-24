//! The kinds of events.
use runique::prelude::*;

use super::event_list::Counts;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// A kind of event the member may create.
pub(super) struct Kind {
    pub(super) key: &'static str,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) label: &'static str,
    tag: &'static str,
    description: &'static str,
    /// The title of a new one.
    pub(super) title: &'static str,
    /// What the list counts, and its text.
    pub(super) counted: (fn(&Counts) -> i64, &'static str),
}

pub(super) static KINDS: [Kind; 6] = [
    Kind {
        key: "TOURNAMENT",
        icon: "trophy",
        tone: "warning",
        label: "ev_type_tournament",
        tag: "ev_tournament_tag",
        description: "ev_tournament_desc",
        title: "ev_new_tournament",
        counted: (|counts| counts.registrations, "ev_count_registrations"),
    },
    Kind {
        key: "CUSTOM",
        icon: "calendar",
        tone: "neutral",
        label: "ev_type_custom",
        tag: "ev_custom_tag",
        description: "ev_custom_desc",
        title: "ev_new_event",
        counted: (|counts| counts.registrations, "ev_count_registrations"),
    },
    Kind {
        key: "QUIZ",
        icon: "help-circle",
        tone: "primary",
        label: "ev_type_quiz",
        tag: "ev_quiz_tag",
        description: "ev_quiz_desc",
        title: "ev_new_quiz",
        counted: (|counts| counts.questions, "ev_count_questions"),
    },
    Kind {
        key: "CTF",
        icon: "flag",
        tone: "success",
        label: "ev_type_ctf",
        tag: "ev_ctf_tag",
        description: "ev_ctf_desc",
        title: "ev_new_ctf",
        counted: (|counts| counts.ctf_challenges, "ev_count_challenges"),
    },
    Kind {
        key: "ADVENT",
        icon: "gift",
        tone: "danger",
        label: "ev_type_advent",
        tag: "ev_advent_tag",
        description: "ev_advent_desc",
        title: "ev_type_advent",
        counted: (|counts| counts.participants, "ev_count_participants"),
    },
    Kind {
        key: "EGG_HUNT",
        icon: "sparkles",
        tone: "warning",
        label: "ev_type_egg_hunt",
        tag: "ev_egg_hunt_tag",
        description: "ev_egg_hunt_desc",
        title: "ev_type_egg_hunt",
        counted: (|counts| counts.participants, "ev_count_participants"),
    },
];

#[derive(Serialize)]
pub(super) struct KindCard {
    pub(super) key: &'static str,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) label: String,
    tag: String,
    description: String,
}

impl KindCard {
    pub(super) fn of(kind: &Kind) -> Self {
        Self {
            key: kind.key,
            icon: kind.icon,
            tone: kind.tone,
            label: text(kind.label),
            tag: text(kind.tag),
            description: text(kind.description),
        }
    }
}
