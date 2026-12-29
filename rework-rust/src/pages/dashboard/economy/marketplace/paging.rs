//! The search, the filters and the pages of the listings and of the past sales, as the
//! address holds them.
use runique::prelude::*;

use super::{Asked, address_of, answer::Lines};
use base_web::response::Failure;
use guild_economy::marketplace::listings::Asked as AskedOfRoute;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::form_choices::{Select, SelectOption},
    page::page_links::query_of,
    writing::translated_texts::{text, text_with},
};

/// The first of each is the usual one, which the address leaves out.
const KINDS: [(&str, &str); 3] = [
    ("all", "mar_type_all"),
    ("FIXED_PRICE", "mar_type_buy_now"),
    ("AUCTION", "mar_type_auction"),
];
const SORTS: [(&str, &str); 4] = [
    ("recent", "mar_sort_recent"),
    ("ending", "mar_sort_ending"),
    ("price_asc", "mar_sort_price_asc"),
    ("price_desc", "mar_sort_price_desc"),
];

#[derive(Clone, Copy)]
pub struct Filters<'a> {
    guild_id: &'a str,
    tab: &'a str,
    search: &'a str,
    kind: &'static str,
    sort: &'static str,
    /// From 0.
    page: u64,
}

/// Where a list stands among its pages; it has none with a single page.
#[derive(Serialize)]
pub struct Pages {
    position: String,
    previous: Option<String>,
    next: Option<String>,
    next_label: String,
}

fn known(names: &[(&'static str, &str)], asked: Option<&str>) -> &'static str {
    let found = names.iter().find(|(name, _)| Some(*name) == asked);
    found.map_or(names[0].0, |(name, _)| name)
}

impl<'a> Filters<'a> {
    pub fn of(guild_id: &'a str, tab: &'a str, asked: &'a Asked) -> Self {
        let page = asked
            .page
            .as_deref()
            .and_then(|page| page.parse::<u64>().ok());
        Self {
            guild_id,
            tab,
            search: asked.search.as_deref().unwrap_or_default().trim(),
            kind: known(&KINDS, asked.kind.as_deref()),
            sort: known(&SORTS, asked.sort.as_deref()),
            page: page.unwrap_or(1).saturating_sub(1),
        }
    }

    pub fn search(&self) -> &'a str {
        self.search
    }

    /// The kind the search keeps; empty for all of them.
    pub fn kind(&self) -> &'static str {
        unusual(self.kind, &KINDS)
    }

    /// The page asked, or the last one for a page past the end. `route`: the call of
    /// the one that lists them.
    pub async fn read<T, R>(&mut self, route: impl Fn(Query<AskedOfRoute>) -> R) -> Option<Lines<T>>
    where
        T: serde::de::DeserializeOwned,
        R: Future<Output = Result<Response, Failure>>,
    {
        let mut found: Lines<T> = self.read_once(&route).await?;
        if found.rows.is_empty() && found.total > 0 && self.page > 0 {
            self.page = pages_of(&found) - 1;
            found = self.read_once(&route).await?;
        }
        Some(found)
    }

    async fn read_once<T, R>(&self, route: impl Fn(Query<AskedOfRoute>) -> R) -> Option<Lines<T>>
    where
        T: serde::de::DeserializeOwned,
        R: Future<Output = Result<Response, Failure>>,
    {
        let page = self.page.to_string();
        let query = query_of(&[
            ("page", &page),
            ("search", self.search),
            ("type", self.kind),
            ("sort", self.sort),
        ]);
        let asked = query_in(&format!("/marketplace{query}")).ok()?;
        read_answer(route(asked)).await
    }

    fn to(&self, page: u64) -> String {
        let page = if page == 0 {
            String::new()
        } else {
            (page + 1).to_string()
        };
        let query = query_of(&[
            ("search", self.search),
            ("type", self.kind()),
            ("sort", unusual(self.sort, &SORTS)),
            ("page", &page),
        ]);
        format!("{}{query}", address_of(self.guild_id, self.tab))
    }

    pub fn kinds(&self) -> Vec<PageTab> {
        let links = KINDS.iter().map(|&(kind, label)| PageTab {
            label: text(label),
            icon: "",
            href: Self { kind, ..*self }.to(0),
            active: kind == self.kind,
        });
        links.collect()
    }

    pub fn sorts(&self) -> Select {
        let sorts = SORTS.iter();
        Select {
            name: "sort",
            label: text("mar_sort_label"),
            options: sorts
                .map(|(sort, label)| SelectOption::of(sort, label, *sort == self.sort))
                .collect(),
        }
    }

    pub fn pages<T>(&self, found: &Lines<T>) -> Option<Pages> {
        let count = pages_of(found);
        (count > 1).then(|| Pages {
            position: text_with(
                "mar_page_of",
                &[
                    ("page", &(self.page + 1).to_string()),
                    ("count", &count.to_string()),
                ],
            ),
            previous: self.page.checked_sub(1).map(|page| self.to(page)),
            next: (self.page + 1 < count).then(|| self.to(self.page + 1)),
            next_label: text("audit_next"),
        })
    }
}

fn unusual(name: &'static str, names: &[(&'static str, &str)]) -> &'static str {
    if name == names[0].0 { "" } else { name }
}

fn pages_of<T>(found: &Lines<T>) -> u64 {
    found.total.div_ceil(found.page_size.max(1)).max(1)
}
