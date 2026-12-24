//! The players of the game, the best first, what they own and what they are.
mod bot_answers;
mod rows;

use runique::prelude::*;

use super::{Known, settings::Reset};
use base::common::writing::format::is_discord_id;
use bot_answers::{Answer, Inventory, Player};
use guild_economy::{self as economy, objects::inventories, people::players};
use pages_core::dashboard::{
    economy::game_items::{self, Items},
    shared::{
        answers::route_answers::{path_with, read_answer},
        page::page_links::link_to,
        writing::translated_texts::text_with,
    },
};
use rows::{Bag, Edited, Row};

const BY_PAGE: usize = 50;

#[derive(Serialize)]
pub struct PlayersTab {
    search: String,
    /// `None` when the bot doesn't answer.
    found: Option<Found>,
    /// Empty when there is no one to erase.
    resets: Vec<Reset>,
    edited: Option<Edited>,
    bag: Option<Bag>,
}

#[derive(Serialize)]
struct Found {
    players: Vec<Row>,
    /// `2 / 7`; `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

impl PlayersTab {
    pub async fn of(known: &Known<'_>, shows_files: bool) -> Self {
        let visit = known.visit;
        let asked = known.asked;
        let search = asked.q.as_deref().unwrap_or_default().trim().to_owned();
        let page = asked.page.unwrap_or(1).max(1);
        let opened = |id: &Option<String>| {
            id.clone()
                .filter(|id| known.may_manage && is_discord_id(id))
        };
        let bag = opened(&asked.bag);
        let held = async {
            let owner = bag.as_ref()?;
            read_answer::<Inventory>(async {
                inventories::read(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("user_id", owner)?,
                )
                .await
            })
            .await
        };
        let catalog = async {
            bag.as_ref()?;
            read_answer::<Items>(economy::objects::items::read(
                visit.engine(),
                visit.member.clone(),
            ))
            .await
        };
        let (answer, held, catalog) = tokio::join!(
            read_answer::<Answer>(players::read(visit.engine(), visit.member.clone())),
            held,
            catalog
        );
        let place = place_of(known.address, &search, page);
        let find = |id: &str| {
            let players = &answer.as_ref()?.players;
            players.iter().find(|player| player.user_id == id)
        };
        Self {
            edited: opened(&asked.edit)
                .and_then(|id| find(&id).map(|player| player.edited(known, place.clone()))),
            bag: bag.as_deref().and_then(find).map(|player| Bag {
                title: text_with("eco_inventory_title", &[("name", player.name())]),
                gives: format!("{}/players/{}/items", known.home, player.user_id),
                items: catalog.map_or_else(Vec::new, |catalog| game_items::choices(&catalog.items)),
                held: held.map(|held| {
                    let rows = held.inventory.iter();
                    rows.map(|held| held.row(known.home, &player.user_id))
                        .collect()
                }),
                closes_to: place.clone(),
            }),
            resets: if known.may_manage
                && answer
                    .as_ref()
                    .is_some_and(|answer| !answer.players.is_empty())
            {
                vec![Reset::of_players()]
            } else {
                Vec::new()
            },
            found: answer
                .as_ref()
                .map(|answer| Found::of(&answer.players, known, &search, page, shows_files)),
            search,
        }
    }
}

/// The address of a page of the list, `search` kept.
fn place_of(address: &str, search: &str, page: usize) -> String {
    let asked = search_of(search, page);
    if asked.is_empty() {
        address.to_owned()
    } else {
        format!("{address}?{asked}")
    }
}

/// What it asks after its `?`.
pub fn search_of(search: &str, page: usize) -> String {
    let mut asked = Vec::new();
    if !search.is_empty() {
        asked.push(format!("q={}", urlencoding::encode(search)));
    }
    if page > 1 {
        asked.push(format!("page={page}"));
    }
    asked.join("&")
}

/// `place` with one more thing asked.
fn address_with(place: &str, name: &str, value: &str) -> String {
    let separator = if place.contains('?') { '&' } else { '?' };
    format!("{place}{separator}{name}={value}")
}

impl Found {
    fn of(players: &[Player], known: &Known, search: &str, page: usize, shows_files: bool) -> Self {
        // Those as good as each other share their rank, which a search keeps.
        let mut rank = 0;
        let mut previous = None;
        let ranked: Vec<_> = players
            .iter()
            .enumerate()
            .map(|(index, player)| {
                let level = (player.level, player.xp);
                if previous != Some(level) {
                    rank = index + 1;
                }
                previous = Some(level);
                (rank, player)
            })
            .filter(|(_, player)| player.matches(&search.to_lowercase()))
            .collect();
        let pages = ranked.len().div_ceil(BY_PAGE).max(1);
        let page = page.min(pages);
        let place = place_of(known.address, search, page);
        let guild_id = known.visit.guild_id();
        Self {
            position: (pages > 1).then(|| format!("{page} / {pages}")),
            previous: (page > 1).then(|| place_of(known.address, search, page - 1)),
            next: (page < pages).then(|| place_of(known.address, search, page + 1)),
            players: ranked
                .iter()
                .skip((page - 1) * BY_PAGE)
                .take(BY_PAGE)
                .map(|(rank, player)| Row {
                    rank: format!("#{rank}"),
                    file: shows_files
                        .then(|| link_to(guild_id, &format!("/members/{}", player.user_id))),
                    edit: address_with(&place, "edit", &player.user_id),
                    inventory: address_with(&place, "bag", &player.user_id),
                    ..player.row()
                })
                .collect(),
        }
    }
}
