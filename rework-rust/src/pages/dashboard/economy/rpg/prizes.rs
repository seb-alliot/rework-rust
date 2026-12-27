//! What a dungeon or a series of fish gives: how it is shown, and how it is picked.
use std::{borrow::Cow, collections::HashMap};

use runique::prelude::*;

use super::{
    Known,
    figures::{Figure, REWARD},
    titles::{self, Title},
};
use dashboard_frame::{
    economy::game_items::{self, Item, Items, NamedItem},
    visit::member_visit::Visit,
};
use guild_economy as economy;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::{number, text},
};

#[derive(Default)]
pub struct Prize<'a> {
    pub coins: i64,
    pub xp: i64,
    /// Its name.
    pub item: Option<&'a str>,
    /// Its id, like the role's.
    pub title: Option<&'a str>,
    pub role: Option<&'a str>,
}

/// One line of what is given.
#[derive(Serialize)]
pub struct Fact<'a> {
    /// Empty without one.
    pub icon: &'static str,
    pub label: Cow<'a, str>,
}

/// The names of the fields of a prize.
pub struct Names {
    pub coins: &'static str,
    pub xp: &'static str,
    pub item: &'static str,
    pub title: &'static str,
    pub role: &'static str,
}

/// As `rpg_prizes` of `components/rpg/fields.html` takes it.
#[derive(Serialize)]
pub struct Prizes<'a> {
    figures: [Figure; 2],
    item: Pick<'a>,
    title: Pick<'a>,
    role: Pick<'a>,
}

#[derive(Serialize)]
struct Pick<'a> {
    name: &'static str,
    value: &'a str,
}

/// What can be picked.
#[derive(Serialize)]
pub struct Offered {
    items: Vec<NamedItem>,
    titles: Vec<Choice>,
    no_title: String,
    roles: Vec<Choice>,
}

impl<'a> Fact<'a> {
    pub fn of(icon: &'static str, label: impl Into<Cow<'a, str>>) -> Self {
        let label = label.into();
        Self { icon, label }
    }
}

/// The names of the roles of the server, by id.
pub type RoleNames<'a> = HashMap<&'a str, &'a str>;

pub fn names_of(roles: &[Choice]) -> RoleNames<'_> {
    let roles = roles.iter();
    roles
        .map(|role| (role.id.as_str(), role.name.as_str()))
        .collect()
}

/// The items a form picks from; empty when the bot doesn't answer.
pub async fn saved_items(visit: &Visit) -> Vec<Item> {
    let items = economy::objects::items::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Items>(items).await;
    answer.map(|answer| answer.items).unwrap_or_default()
}

/// What `read` gives when it is asked for, else nothing.
pub async fn only_if<T: Default>(is_asked: bool, read: impl Future<Output = T>) -> T {
    if is_asked { read.await } else { T::default() }
}

impl<'a> Prize<'a> {
    pub fn is_empty(&self) -> bool {
        let is_filled = |value: Option<&str>| value.is_some_and(|value| !value.is_empty());
        self.coins <= 0
            && self.xp <= 0
            && !is_filled(self.item)
            && !is_filled(self.title)
            && !is_filled(self.role)
    }

    /// `xp`: its unit; `title`: the name of the title.
    pub fn facts(
        &self,
        xp: &str,
        title: Option<&'a str>,
        roles: &RoleNames<'a>,
        known: &Known,
    ) -> Vec<Fact<'a>> {
        let mut facts = Vec::new();
        if self.coins > 0 {
            let coins = format!("+{} {}", number(self.coins), known.config.currency_name);
            facts.push(Fact::of("coins", coins.trim().to_owned()));
        }
        if self.xp > 0 {
            facts.push(Fact::of("", format!("+{} {xp}", number(self.xp))));
        }
        if let Some(item) = self.item.filter(|item| !item.is_empty()) {
            facts.push(Fact::of("package", item));
        }
        if let Some(title) = title {
            facts.push(Fact::of("award", title));
        }
        if let Some(id) = self.role.filter(|id| !id.is_empty()) {
            facts.push(match roles.get(id) {
                Some(name) => Fact::of("", *name),
                None => Fact::of("", format!("@{id}")),
            });
        }
        facts
    }
}

impl<'a> Prizes<'a> {
    /// `xp`: the label of its field.
    pub fn of(prize: &Prize<'a>, names: &Names, xp: String, known: &Known) -> Self {
        let currency = &known.config.currency_name;
        let coins = if currency.is_empty() {
            text("eco_fish_field_value")
        } else {
            currency.clone()
        };
        let pick = |name, value: Option<&'a str>| Pick {
            name,
            value: value.unwrap_or_default(),
        };
        Self {
            figures: [
                Figure::labelled(names.coins, coins, prize.coins, REWARD),
                Figure::labelled(names.xp, xp, prize.xp, REWARD),
            ],
            item: pick(names.item, prize.item),
            title: pick(names.title, prize.title),
            role: pick(names.role, prize.role),
        }
    }
}

impl Offered {
    /// `prizes`: those already picked, kept even when they are gone.
    pub fn of(prizes: &[&Prize], items: &[Item], titles: &[Title], roles: &[Choice]) -> Self {
        let picked = prizes
            .iter()
            .filter_map(|prize| prize.item)
            .filter(|name| !name.is_empty());
        let picked_roles = prizes.iter().filter_map(|prize| prize.role);
        Self {
            items: game_items::by_name(items.iter(), picked),
            titles: titles::choices(titles),
            no_title: titles::none_picked(titles),
            roles: with_missing_ids(roles.to_vec(), picked_roles, "@"),
        }
    }
}
