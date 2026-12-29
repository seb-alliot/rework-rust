//! The players of the game, the best first, what they own and what they are.
mod bot_answers;
mod rows;

use runique::prelude::*;

use super::{Asked, Known, settings::Reset};
use base_writing::format::is_discord_id;
use bot_answers::{Answer, Inventory, Player};
use dashboard_frame::{
    economy::game_items::{self, Items},
    visit::member_visit::Visit,
};
use guild_economy::{
    objects::{inventories, items},
    people::players,
};
use rows::{Bag, Edited, Links, Row};
use tools::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::link_to,
    writing::translated_texts::text_with,
};

const BY_PAGE: usize = 50;

#[derive(Serialize)]
pub struct PlayersTab<'a> {
    search: &'a str,
    /// `None` when the bot doesn't answer.
    found: Option<Found<'a>>,
    /// Empty when there is no one to erase.
    resets: Vec<Reset>,
    edited: Option<Edited>,
    bag: Option<Bag<'a>>,
}

#[derive(Serialize)]
struct Found<'a> {
    players: Vec<Row<'a>>,
    /// `2 / 7`; `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

/// What this tab reads.
pub struct Read {
    answer: Option<Answer>,
    /// What the player whose bag is asked holds, and what they can be given.
    held: Option<Inventory>,
    catalog: Option<Items>,
}

impl Read {
    pub async fn of(visit: &Visit, asked: &Asked) -> Self {
        let bag = asked.bag.as_deref().filter(|id| is_discord_id(id));
        let held = async {
            let owner = path_with("user_id", bag?).ok()?;
            let inventory = inventories::read(visit.engine(), visit.member.clone(), owner);
            read_answer(inventory).await
        };
        let catalog = async {
            bag?;
            read_answer(items::read(visit.engine(), visit.member.clone())).await
        };
        let (answer, held, catalog) = tokio::join!(
            read_answer(players::read(visit.engine(), visit.member.clone())),
            held,
            catalog
        );
        Self {
            answer,
            held,
            catalog,
        }
    }
}

impl<'a> PlayersTab<'a> {
    pub fn of(known: &Known<'a>, read: &'a Read) -> Self {
        let asked = known.asked;
        let search = asked.q.as_deref().unwrap_or_default().trim();
        let page = asked.page.unwrap_or(1).max(1);
        let place = place_of(known.address, search, page);
        let players = read.answer.as_ref().map(|answer| answer.players.as_slice());
        let opened = |id: &Option<String>| {
            let id = id.as_deref()?;
            let is_open = known.may_manage && is_discord_id(id);
            let mut players = players.filter(|_| is_open)?.iter();
            players.find(|player| player.user_id == id)
        };
        Self {
            edited: opened(&asked.edit).map(|player| player.edited(known, place.clone())),
            bag: opened(&asked.bag).map(|player| Bag {
                title: text_with("eco_inventory_title", &[("name", player.name())]),
                gives: format!("{}/players/{}/items", known.home, player.user_id),
                items: read
                    .catalog
                    .as_ref()
                    .map_or_else(Vec::new, |catalog| game_items::choices(&catalog.items)),
                held: read.held.as_ref().map(|held| {
                    let rows = held.inventory.iter();
                    rows.map(|held| held.row(known.home, &player.user_id))
                        .collect()
                }),
                closes_to: place,
            }),
            resets: if known.may_manage && players.is_some_and(|players| !players.is_empty()) {
                vec![Reset::of_players()]
            } else {
                Vec::new()
            },
            found: players.map(|players| Found::of(players, known, search, page)),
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
        asked.push(format!("q={}", runique::urlencoding::encode(search)));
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

impl<'a> Found<'a> {
    fn of(players: &'a [Player], known: &Known, search: &str, page: usize) -> Self {
        // Those as good as each other share their rank, which a search keeps.
        let searched = search.to_lowercase();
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
            .filter(|(_, player)| player.matches(&searched))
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
                .map(|(rank, player)| {
                    let id = &player.user_id;
                    let file = known
                        .may_see_members
                        .then(|| link_to(guild_id, &format!("/members/{id}")));
                    let links = Links {
                        file,
                        edit: address_with(&place, "edit", id),
                        inventory: address_with(&place, "bag", id),
                    };
                    player.row(*rank, links)
                })
                .collect(),
        }
    }
}
