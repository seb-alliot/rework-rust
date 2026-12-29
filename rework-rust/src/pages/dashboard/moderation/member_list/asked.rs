//! What the address asks for: the search, the filters and the order. A filtered list
//! survives a reload and is shared by its address.
use runique::prelude::*;

use super::{
    PATH,
    filters::{INACTIVE, JOINED, KIND, ORDER, PRESENCE, SORT},
};
use base_writing::format::is_discord_id;
use tools::{
    forms::form_choices::{Choice, Select, SelectOption},
    page::page_links::link_to,
    writing::translated_texts::{labeled, text},
};

const PAGE_SIZES: [u32; 3] = [12, 24, 48];

const PAGE_SIZE: u32 = 24;

/// In place of a role: the members who have none.
const NO_ROLE: &str = "none";

const ANYONE: &str = "all";

/// The search, as the page's address writes it. A filter is one of its known
/// values: the first when it isn't.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    sort: String,
    order: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    role: String,
    joined: String,
    inactive: String,
    limit: Option<u32>,
    pub(super) page: Option<u32>,
}

/// The search once checked.
#[derive(Clone)]
pub(super) struct Search {
    pub(super) text: String,
    sort: &'static str,
    order: &'static str,
    kind: &'static str,
    presence: &'static str,
    /// The id of a role, `none`, or empty.
    role: String,
    joined: &'static str,
    inactive: &'static str,
    size: u32,
    pub(super) page: u32,
}

impl Search {
    pub(super) fn checked(asked: Asked) -> Self {
        Self {
            text: asked.q.trim().to_string(),
            sort: SORT.checked(&asked.sort),
            order: ORDER.checked(&asked.order),
            kind: KIND.checked(&asked.kind),
            presence: PRESENCE.checked(&asked.status),
            role: Some(asked.role)
                .filter(|role| role == NO_ROLE || is_discord_id(role))
                .unwrap_or_default(),
            joined: JOINED.checked(&asked.joined),
            inactive: INACTIVE.checked(&asked.inactive),
            size: asked
                .limit
                .filter(|size| PAGE_SIZES.contains(size))
                .unwrap_or(PAGE_SIZE),
            page: asked.page.unwrap_or(1).max(1),
        }
    }

    /// Where our own route looks for them.
    pub(super) fn route(&self) -> String {
        self.route_of(self.size, self.page)
    }

    fn route_of(&self, size: u32, page: u32) -> String {
        format!(
            "/members/search?q={}&limit={size}&page={page}&sortBy={}&sortOrder={}&botFilter={}&serverStatus={}&role={}&joinedWithinDays={}&inactiveDays={}",
            runique::urlencoding::encode(&self.text),
            self.sort,
            self.order,
            self.kind,
            self.presence,
            self.role,
            self.joined,
            self.inactive,
        )
    }

    /// The same, for how many there are.
    pub(super) fn counting_route(&self) -> String {
        self.route_of(1, 1)
    }

    /// What differs from the page without any filter, as an address holds it.
    pub(super) fn query(&self) -> String {
        let written = |name: &str, value: &str| {
            (!value.is_empty()).then(|| format!("{name}={}", runique::urlencoding::encode(value)))
        };
        let parts = [
            written("q", &self.text),
            SORT.in_address(self.sort),
            ORDER.in_address(self.order),
            KIND.in_address(self.kind),
            PRESENCE.in_address(self.presence),
            written("role", &self.role),
            JOINED.in_address(self.joined),
            INACTIVE.in_address(self.inactive),
            (self.size != PAGE_SIZE).then(|| format!("limit={}", self.size)),
            (self.page > 1).then(|| format!("page={}", self.page)),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join("&")
    }

    pub(super) fn is_plain(&self) -> bool {
        self.at_page(1).query().is_empty()
    }

    fn at_page(&self, page: u32) -> Self {
        Self {
            page,
            ..self.clone()
        }
    }

    pub(super) fn address(&self, guild_id: &str) -> String {
        let page = link_to(guild_id, PATH);
        match self.query() {
            query if query.is_empty() => page,
            query => format!("{page}?{query}"),
        }
    }

    /// The address of another page of the same search.
    pub(super) fn page_address(&self, guild_id: &str, page: u32) -> String {
        self.at_page(page).address(guild_id)
    }

    /// The searches to try when nobody is found: each filter lifted alone, then all of
    /// them. Each with the text of what it lifts. None for the page without any filter.
    pub(super) fn relaxed(&self) -> Vec<(&'static str, Self)> {
        let is_filtered = !self.text.is_empty()
            || self.kind != KIND.usual()
            || self.presence != PRESENCE.usual()
            || !(self.role.is_empty() && self.joined.is_empty() && self.inactive.is_empty());
        if !is_filtered {
            return Vec::new();
        }
        let first = self.at_page(1);
        let mut all = first.clone();
        let mut searches = Vec::new();
        let mut lift = |is_set: bool, name: &'static str, lifted: fn(&mut Self)| {
            if is_set {
                let mut search = first.clone();
                lifted(&mut search);
                lifted(&mut all);
                searches.push((name, search));
            }
        };
        lift(self.kind != ANYONE, "mb_suggest_type", |search| {
            search.kind = ANYONE;
        });
        lift(self.presence != ANYONE, "mb_suggest_presence", |search| {
            search.presence = ANYONE;
        });
        lift(!self.role.is_empty(), "mb_suggest_role", |search| {
            search.role.clear();
        });
        lift(!self.joined.is_empty(), "mb_suggest_joined", |search| {
            search.joined = "";
        });
        lift(!self.inactive.is_empty(), "mb_suggest_inactive", |search| {
            search.inactive = "";
        });
        if searches.len() > 1 {
            searches.push((ALL_LIFTED, all));
        }
        searches
    }

    pub(super) fn selects(&self, roles: &[Choice]) -> Vec<Select> {
        let sizes = Select {
            name: "limit",
            label: text("mb_per_page"),
            options: PAGE_SIZES
                .iter()
                .map(|size| SelectOption {
                    value: size.to_string(),
                    label: labeled(text("mb_per_page"), size),
                    picked: *size == self.size,
                })
                .collect(),
        };
        vec![
            SORT.select(self.sort),
            ORDER.select(self.order),
            KIND.select(self.kind),
            PRESENCE.select(self.presence),
            self.role_select(roles),
            JOINED.select(self.joined),
            INACTIVE.select(self.inactive),
            sizes,
        ]
    }

    fn role_select(&self, roles: &[Choice]) -> Select {
        let label = text("mb_filter_role_label");
        let option = |value: &str, name: String| SelectOption {
            value: value.to_string(),
            label: name,
            picked: value == self.role,
        };
        let mut options = vec![
            option("", labeled(&label, text("common_all"))),
            option(NO_ROLE, text("mb_filter_role_none")),
        ];
        options.extend(roles.iter().map(|role| option(&role.id, role.name.clone())));
        // A role that is gone, or Discord that doesn't answer: the filter still shows.
        if !options.iter().any(|option| option.picked) {
            options.push(option(&self.role, self.role.clone()));
        }
        Select {
            name: "role",
            label,
            options,
        }
    }
}

/// The text of the search without any filter.
pub(super) const ALL_LIFTED: &str = "mb_suggest_all";
