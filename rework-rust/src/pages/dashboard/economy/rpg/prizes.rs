//! What a dungeon or a series of fish gives: how it is shown, and how it is picked.
use runique::prelude::*;

use super::{
    Known,
    figures::{Figure, REWARD},
    titles::{self, Title},
};
use guild_economy as economy;
use pages_core::dashboard::{
    economy::game_items::{self, Items, NamedItem},
    shared::{
        answers::route_answers::read_answer,
        forms::form_choices::{Choice, with_missing_choices},
        writing::translated_texts::{number, text},
    },
};

#[derive(Default)]
pub struct Prize {
    pub coins: i64,
    pub xp: i64,
    /// Its name.
    pub item: Option<String>,
    /// Its id, like the role's.
    pub title: Option<String>,
    pub role: Option<String>,
}

/// One line of what is given.
#[derive(Serialize)]
pub struct Fact {
    /// Empty without one.
    pub icon: &'static str,
    pub label: String,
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
pub struct Prizes {
    figures: [Figure; 2],
    item: Pick,
    title: Pick,
    role: Pick,
}

#[derive(Serialize)]
struct Pick {
    name: &'static str,
    value: String,
}

/// What can be picked.
#[derive(Serialize)]
pub struct Offered {
    items: Vec<NamedItem>,
    titles: Vec<Choice>,
    no_title: String,
    roles: Vec<Choice>,
}

impl Fact {
    pub fn of(icon: &'static str, label: String) -> Self {
        Self { icon, label }
    }
}

impl Prize {
    pub fn is_empty(&self) -> bool {
        let is_filled =
            |value: &Option<String>| value.as_ref().is_some_and(|value| !value.is_empty());
        self.coins <= 0
            && self.xp <= 0
            && !is_filled(&self.item)
            && !is_filled(&self.title)
            && !is_filled(&self.role)
    }

    /// `xp`: its unit; `title`: the name of the title.
    pub fn facts(
        &self,
        xp: &str,
        title: Option<&str>,
        roles: &[Choice],
        known: &Known,
    ) -> Vec<Fact> {
        let mut facts = Vec::new();
        if self.coins > 0 {
            let coins = format!("+{} {}", number(self.coins), known.config.currency_name);
            facts.push(Fact::of("coins", coins.trim().to_owned()));
        }
        if self.xp > 0 {
            facts.push(Fact::of("", format!("+{} {xp}", number(self.xp))));
        }
        if let Some(item) = self.item.as_ref().filter(|item| !item.is_empty()) {
            facts.push(Fact::of("package", item.clone()));
        }
        if let Some(title) = title {
            facts.push(Fact::of("award", title.to_owned()));
        }
        if let Some(id) = self.role.as_ref().filter(|id| !id.is_empty()) {
            let role = roles.iter().find(|role| role.id == *id);
            facts.push(Fact::of(
                "",
                role.map_or_else(|| format!("@{id}"), |role| role.name.clone()),
            ));
        }
        facts
    }
}

impl Prizes {
    /// `xp`: the label of its field.
    pub fn of(prize: &Prize, names: &Names, xp: String, known: &Known) -> Self {
        let currency = &known.config.currency_name;
        let coins = if currency.is_empty() {
            text("eco_fish_field_value")
        } else {
            currency.clone()
        };
        let pick = |name, value: &Option<String>| Pick {
            name,
            value: value.clone().unwrap_or_default(),
        };
        Self {
            figures: [
                Figure::labelled(names.coins, coins, prize.coins, REWARD),
                Figure::labelled(names.xp, xp, prize.xp, REWARD),
            ],
            item: pick(names.item, &prize.item),
            title: pick(names.title, &prize.title),
            role: pick(names.role, &prize.role),
        }
    }
}

impl Offered {
    /// `prizes`: those already picked, kept even when they are gone.
    pub async fn of(
        prizes: &[&Prize],
        titles: &[Title],
        roles: Vec<Choice>,
        known: &Known<'_>,
    ) -> Self {
        let items = read_answer::<Items>(economy::objects::items::read(
            known.visit.engine(),
            known.visit.member.clone(),
        ))
        .await;
        let items = items.map(|answer| answer.items).unwrap_or_default();
        let picked = prizes
            .iter()
            .filter_map(|prize| prize.item.as_deref())
            .filter(|name| !name.is_empty());
        let picked_roles: Vec<_> = prizes.iter().map(|prize| &prize.role).collect();
        Self {
            items: game_items::by_name(items.iter(), picked),
            titles: titles::choices(titles),
            no_title: titles::none_picked(titles),
            roles: with_missing_choices(roles, &picked_roles, "@"),
        }
    }
}
