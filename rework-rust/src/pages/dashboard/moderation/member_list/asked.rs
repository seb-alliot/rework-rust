//! What the address asks for: the search, the filters and the order.
use runique::prelude::*;

use super::PATH;
use pages_core::dashboard::shared::{
    forms::form_choices::{Select, SelectOption},
    page::page_links::link_to,
    writing::translated_texts::text,
};

const PAGE_SIZES: [u32; 3] = [12, 24, 48];

const PAGE_SIZE: u32 = 24;

/// The search, as the page's address writes it. A filter is one of its known
/// values: the first when it isn't.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    sort: String,
    order: String,
    kind: String,
    presence: String,
    size: Option<u32>,
    pub(super) page: Option<u32>,
}

/// A filter: its name in the address, its text, and its values with theirs. The
/// first value is the one of a page without filter.
struct Filter {
    name: &'static str,
    label: &'static str,
    values: &'static [(&'static str, &'static str)],
}

const SORT: Filter = Filter {
    name: "sort",
    label: "mb_sort_label",
    values: &[
        ("lastSeenAt", "mb_sort_last_activity"),
        ("messageCount", "mb_sort_messages"),
        ("guildJoinedAt", "mb_sort_joined"),
    ],
};

const ORDER: Filter = Filter {
    name: "order",
    label: "mb_sort_label",
    values: &[("desc", "mb_sort_desc"), ("asc", "mb_sort_asc")],
};

const KIND: Filter = Filter {
    name: "kind",
    label: "mb_filter_type_label",
    values: &[
        ("human", "mb_filter_humans"),
        ("bot", "mb_filter_bots"),
        ("all", "common_all"),
    ],
};

const PRESENCE: Filter = Filter {
    name: "presence",
    label: "mb_filter_presence_label",
    values: &[
        ("on_server", "mb_status_present"),
        ("left", "mb_status_left"),
        ("all", "common_all"),
    ],
};

/// The search once checked.
pub(super) struct Search {
    pub(super) text: String,
    sort: &'static str,
    order: &'static str,
    kind: &'static str,
    presence: &'static str,
    size: u32,
    pub(super) page: u32,
}

impl Filter {
    pub(super) fn checked(&self, asked: &str) -> &'static str {
        self.values
            .iter()
            .find(|(value, _)| *value == asked)
            .unwrap_or(&self.values[0])
            .0
    }

    fn select(&self, picked: &str) -> Select {
        Select {
            name: self.name,
            label: text(self.label),
            options: self
                .values
                .iter()
                .map(|(value, label)| SelectOption {
                    value: (*value).to_string(),
                    label: text(label),
                    picked: *value == picked,
                })
                .collect(),
        }
    }
}

impl Search {
    pub(super) fn checked(asked: Asked) -> Self {
        Self {
            text: asked.q.trim().to_string(),
            sort: SORT.checked(&asked.sort),
            order: ORDER.checked(&asked.order),
            kind: KIND.checked(&asked.kind),
            presence: PRESENCE.checked(&asked.presence),
            size: asked
                .size
                .filter(|size| PAGE_SIZES.contains(size))
                .unwrap_or(PAGE_SIZE),
            page: asked.page.unwrap_or(1).max(1),
        }
    }

    pub(super) fn is_plain(&self) -> bool {
        self.text.is_empty()
            && self.size == PAGE_SIZE
            && [
                (&SORT, self.sort),
                (&ORDER, self.order),
                (&KIND, self.kind),
                (&PRESENCE, self.presence),
            ]
            .iter()
            .all(|(filter, picked)| filter.values[0].0 == *picked)
    }

    /// Where our own route looks for them.
    pub(super) fn route(&self) -> String {
        format!(
            "/members/search?q={}&limit={}&page={}&sortBy={}&sortOrder={}&botFilter={}&serverStatus={}",
            urlencoding::encode(&self.text),
            self.size,
            self.page,
            self.sort,
            self.order,
            self.kind,
            self.presence,
        )
    }

    /// The address of another page of the same search.
    pub(super) fn page_address(&self, guild_id: &str, page: u32) -> String {
        format!(
            "{}?q={}&sort={}&order={}&kind={}&presence={}&size={}&page={page}",
            link_to(guild_id, PATH),
            urlencoding::encode(&self.text),
            self.sort,
            self.order,
            self.kind,
            self.presence,
            self.size,
        )
    }

    pub(super) fn selects(&self) -> Vec<Select> {
        let sizes = Select {
            name: "size",
            label: text("mb_per_page"),
            options: PAGE_SIZES
                .iter()
                .map(|size| SelectOption {
                    value: size.to_string(),
                    label: format!("{} : {size}", text("mb_per_page")),
                    picked: *size == self.size,
                })
                .collect(),
        };
        vec![
            SORT.select(self.sort),
            ORDER.select(self.order),
            KIND.select(self.kind),
            PRESENCE.select(self.presence),
            sizes,
        ]
    }
}
