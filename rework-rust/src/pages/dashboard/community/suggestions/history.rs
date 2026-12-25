//! Every suggestion, whatever became of it.
use runique::prelude::*;

use super::{
    Asked, address,
    answer::{Answer, Page, Status},
    cards::{Card, Reader},
};
use base::common::{web::response::Failure, writing::format::is_discord_id};
use dashboard_frame::visit::member_visit::Visit;
use guild_suggestions::history as guild_history;
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::{Select, SelectOption},
    page::{filter_links::FilterLink, page_links::query_of},
    writing::translated_texts::{text, text_with},
};

/// `category` for the suggestions with none, as the bot reads it.
pub const NO_CATEGORY: &str = "none";

#[derive(Serialize)]
pub struct History {
    address: String,
    statuses: Vec<FilterLink>,
    /// `None` when no suggestion was ever given one.
    categories: Option<Select>,
    /// The filters the choice of a category keeps.
    kept: Vec<(&'static str, String)>,
    member: Option<OneMember>,
    /// `None` when it can't be read.
    cards: Option<Vec<Card>>,
    /// What to say when there is none.
    none: String,
    more: Option<String>,
}

/// Whose suggestions are shown.
#[derive(Serialize)]
struct OneMember {
    label: String,
    everyone: String,
}

/// The filters of the address, once read.
struct Filters<'a> {
    guild_id: &'a str,
    status: Option<Status>,
    category: &'a str,
    member: &'a str,
}

pub async fn load(visit: &Visit, answer: &Answer, reader: &Reader<'_>, asked: &Asked) -> History {
    let filters = Filters {
        guild_id: reader.guild_id,
        status: Status::ALL
            .into_iter()
            .find(|status| Some(status.code()) == asked.status.as_deref()),
        category: asked.category.as_deref().unwrap_or_default(),
        member: asked
            .member
            .as_deref()
            .filter(|id| is_discord_id(id))
            .unwrap_or_default(),
    };
    let query = [
        ("status", filters.status.map_or("", Status::code)),
        ("category", filters.category),
        ("userId", filters.member),
        ("cursor", asked.cursor.as_deref().unwrap_or_default()),
    ];
    let page = read_answer::<Page>(async {
        let query = query_in(&format!("/suggestions/list{}", query_of(&query)))?;
        let answer = guild_history::read(visit.engine(), visit.member.clone(), query);
        Ok::<_, Failure>(answer.await)
    })
    .await;
    let is_filtered =
        filters.status.is_some() || !filters.category.is_empty() || !filters.member.is_empty();
    History {
        address: address(filters.guild_id, "/all", &[]),
        statuses: filters.statuses(),
        categories: filters.categories(answer),
        kept: [
            ("status", filters.status.map_or("", Status::code)),
            ("member", filters.member),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (name, value.to_string()))
        .collect(),
        member: (!filters.member.is_empty()).then(|| {
            let name = page
                .as_ref()
                .and_then(|page| page.suggestions.first())
                .map_or(filters.member, |one| one.author());
            OneMember {
                label: text_with("suggestions_member_filter", &[("name", name)]),
                everyone: Filters {
                    member: "",
                    ..filters
                }
                .to(""),
            }
        }),
        none: if is_filtered {
            String::new()
        } else {
            text("suggestions_empty_desc")
        },
        more: page
            .as_ref()
            .and_then(|page| page.next_cursor.as_deref())
            .map(|cursor| filters.to(cursor)),
        cards: page.map(|page| {
            page.suggestions
                .into_iter()
                .map(|one| reader.card(one))
                .collect()
        }),
    }
}

impl Filters<'_> {
    fn to(&self, cursor: &str) -> String {
        let status = self.status.map_or("", Status::code);
        address(
            self.guild_id,
            "/all",
            &[
                ("status", status),
                ("category", self.category),
                ("member", self.member),
                ("cursor", cursor),
            ],
        )
    }

    fn statuses(&self) -> Vec<FilterLink> {
        let filter = |status: Option<Status>| FilterLink {
            label: text(status.map_or("suggestions_filter_all", Status::label)),
            href: Filters { status, ..*self }.to(""),
            active: status == self.status,
        };
        std::iter::once(None)
            .chain(Status::ALL.into_iter().map(Some))
            .map(filter)
            .collect()
    }

    /// Those of the server, and those it dropped that suggestions still have.
    fn categories(&self, answer: &Answer) -> Option<Select> {
        let mut names: Vec<&str> = answer
            .config
            .categories
            .iter()
            .map(String::as_str)
            .collect();
        let used = answer.category_stats.iter();
        for name in used.filter_map(|stats| stats.category.as_deref()) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if names.is_empty() && self.category.is_empty() {
            return None;
        }
        let option = |value: &str, label: String| SelectOption {
            value: value.to_string(),
            label,
            picked: value == self.category,
        };
        let mut options = vec![option("", text("suggestions_category_all"))];
        options.extend(names.into_iter().map(|name| option(name, name.to_string())));
        options.push(option(NO_CATEGORY, text("suggestions_category_none")));
        Some(Select {
            name: "category",
            label: text("suggestions_category_filter_label"),
            options,
        })
    }
}
