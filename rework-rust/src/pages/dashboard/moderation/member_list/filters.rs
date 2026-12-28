//! The filters of the list, by the names the address gives them.
use tools::{
    forms::form_choices::{Select, SelectOption},
    writing::translated_texts::{labeled, text, text_with},
};

/// A filter: its name in the address, its text, and its values with theirs. The
/// first value is the one of a page without filter.
pub(super) struct Filter {
    name: &'static str,
    label: &'static str,
    values: &'static [(&'static str, &'static str)],
}

pub(super) const SORT: Filter = Filter {
    name: "sort",
    label: "mb_sort_label",
    values: &[
        ("lastSeenAt", "mb_sort_last_activity"),
        ("messageCount", "mb_sort_messages"),
        ("guildJoinedAt", "mb_sort_joined"),
    ],
};

pub(super) const ORDER: Filter = Filter {
    name: "order",
    label: "mb_sort_label",
    values: &[("desc", "mb_sort_desc"), ("asc", "mb_sort_asc")],
};

pub(super) const KIND: Filter = Filter {
    name: "type",
    label: "mb_filter_type_label",
    values: &[
        ("human", "mb_filter_humans"),
        ("bot", "mb_filter_bots"),
        ("all", "common_all"),
    ],
};

pub(super) const PRESENCE: Filter = Filter {
    name: "status",
    label: "mb_filter_presence_label",
    values: &[
        ("on_server", "mb_status_present"),
        ("left", "mb_status_left"),
        ("all", "common_all"),
    ],
};

/// How long ago they joined at most, in days.
pub(super) const JOINED: Filter = Filter {
    name: "joined",
    label: "mb_filter_joined_label",
    values: &[("", "common_all"), ("7", DAYS), ("30", DAYS), ("90", DAYS)],
};

/// For how many days nothing was seen of them.
pub(super) const INACTIVE: Filter = Filter {
    name: "inactive",
    label: "mb_filter_inactive_label",
    values: &[
        ("", "common_all"),
        ("30", DAYS),
        ("90", DAYS),
        ("180", DAYS),
    ],
};

/// The text of a number of days, which says nothing without the one of its filter.
const DAYS: &str = "mb_filter_days";

impl Filter {
    pub(super) fn usual(&self) -> &'static str {
        self.values[0].0
    }

    pub(super) fn checked(&self, asked: &str) -> &'static str {
        let known = self.values.iter().find(|(value, _)| *value == asked);
        known.unwrap_or(&self.values[0]).0
    }

    /// What `picked` adds to an address, unless it is the usual one.
    pub(super) fn in_address(&self, picked: &str) -> Option<String> {
        (picked != self.usual()).then(|| format!("{}={picked}", self.name))
    }

    pub(super) fn select(&self, picked: &str) -> Select {
        let label = text(self.label);
        let counts_days = self.values.iter().any(|(_, said)| *said == DAYS);
        let options = self.values.iter().map(|(value, said)| {
            let said = text_with(said, &[("count", value)]);
            SelectOption {
                value: (*value).to_string(),
                label: if counts_days {
                    labeled(&label, said)
                } else {
                    said
                },
                picked: *value == picked,
            }
        });
        Select {
            name: self.name,
            options: options.collect(),
            label,
        }
    }
}
