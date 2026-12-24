//! The players of the game, the best first, what they own and what they are.
use runique::prelude::*;

use super::{Known, settings::Reset};
use crate::guild::economy;
use crate::guild::economy::inventories;
use crate::guild::economy::players;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::{
    common::format::is_discord_id,
    pages::dashboard::economy::game_items::{self, Items},
    pages::dashboard::shared::{
        discord_text::{Piece, pieces},
        form_choices::Choice,
        page_links::link_to,
        translated_texts::{number, text, text_with},
    },
};

const BY_PAGE: usize = 50;

/// `/economy/players`, as the bot answers it, the best first.
#[derive(Deserialize)]
struct Answer {
    players: Vec<Player>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    user_id: String,
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    level: i64,
    xp: i64,
    balance: i64,
    health: i64,
    max_health: i64,
    energy: i64,
    attack: i64,
    defense: i64,
    speed: i64,
    skill_points: i64,
    stat_points: i64,
    weapon: Option<Worn>,
    armor: Option<Worn>,
    #[serde(default)]
    accessories: Vec<Worn>,
    #[serde(default)]
    bag_size: i64,
    is_traveling: bool,
    travel_destination: Option<String>,
    rpg_guild: Option<Worn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Worn {
    name: String,
    emoji: Option<String>,
    #[serde(default)]
    atk_bonus: i64,
    #[serde(default)]
    def_bonus: i64,
}

/// `/economy/players/{id}/inventory`, as the bot answers it.
#[derive(Deserialize)]
struct Inventory {
    inventory: Vec<Held>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    item_id: String,
    quantity: i64,
    equipped: bool,
    #[serde(default)]
    upgrade: i64,
    item: HeldItem,
}

#[derive(Deserialize)]
struct HeldItem {
    name: String,
    #[serde(default)]
    emoji: String,
    #[serde(rename = "type")]
    kind: String,
}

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

#[derive(Serialize)]
struct Row {
    id: String,
    rank: String,
    name: String,
    avatar_url: Option<String>,
    /// `None` for who can't see the members.
    file: Option<String>,
    stats: [String; 3],
    balance: String,
    progress: String,
    gear: Vec<Gear>,
    bag: String,
    health: Gauge,
    energy: Gauge,
    /// Where they are, or where they go.
    place_label: String,
    place: String,
    is_traveling: bool,
    guild: Option<Gear>,
    edit: String,
    inventory: String,
}

#[derive(Serialize)]
struct Gear {
    emoji: Vec<Piece>,
    label: String,
    /// Nothing is worn there.
    is_missing: bool,
}

#[derive(Serialize)]
struct Gauge {
    percent: i64,
    label: String,
}

#[derive(Serialize)]
struct Edited {
    title: String,
    saves: String,
    figures: Vec<Figure>,
    closes_to: String,
}

#[derive(Serialize)]
struct Figure {
    id: String,
    name: &'static str,
    label: String,
    value: i64,
    min: i64,
}

#[derive(Serialize)]
struct Bag {
    title: String,
    /// Where an item given is sent.
    gives: String,
    items: Vec<Choice>,
    /// `None` when the bot doesn't answer.
    held: Option<Vec<HeldRow>>,
    closes_to: String,
}

#[derive(Serialize)]
struct HeldRow {
    name: String,
    emoji: Vec<Piece>,
    quantity: String,
    kind: String,
    is_worn: bool,
    upgrade: Option<String>,
    removes: Removal,
    /// `None` for a single one.
    removes_all: Option<Removal>,
}

#[derive(Serialize)]
struct Removal {
    address: String,
    question: String,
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
            read_answer::<Items>(economy::items::read(visit.engine(), visit.member.clone())).await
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
fn with(place: &str, name: &str, value: &str) -> String {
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
                    edit: with(&place, "edit", &player.user_id),
                    inventory: with(&place, "bag", &player.user_id),
                    ..player.row()
                })
                .collect(),
        }
    }
}

impl Player {
    fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }

    /// `search`: in lower case.
    fn matches(&self, search: &str) -> bool {
        self.user_id.contains(search)
            || self.username.to_lowercase().contains(search)
            || self.name().to_lowercase().contains(search)
    }

    /// Its rank and its links are left out.
    fn row(&self) -> Row {
        let mut gear = vec![
            Gear::worn(self.weapon.as_ref(), "⚔️", "eco_no_weapon", |weapon| {
                format!("{} (+{} ATK)", weapon.name, weapon.atk_bonus)
            }),
            Gear::worn(self.armor.as_ref(), "🛡️", "eco_no_armor", |armor| {
                format!("{} (+{} DEF)", armor.name, armor.def_bonus)
            }),
        ];
        gear.extend(self.accessories.iter().map(|accessory| {
            Gear::worn(Some(accessory), "💍", "", |accessory| {
                accessory.name.clone()
            })
        }));
        Row {
            id: self.user_id.clone(),
            rank: String::new(),
            name: self.name().to_owned(),
            avatar_url: self.avatar_url.clone(),
            file: None,
            stats: [
                format!("⚔️ {} ATK", number(self.attack)),
                format!("🛡️ {} DEF", number(self.defense)),
                format!("⚡ {} SPD", number(self.speed)),
            ],
            balance: number(self.balance),
            progress: text_with(
                "eco_player_level_xp",
                &[("level", &number(self.level)), ("xp", &number(self.xp))],
            ),
            gear,
            bag: text_with("eco_player_bag_size", &[("count", &number(self.bag_size))]),
            health: Gauge {
                percent: (self.health * 100 / self.max_health.max(1)).clamp(0, 100),
                label: format!("{} / {} HP", number(self.health), number(self.max_health)),
            },
            energy: Gauge {
                percent: self.energy.clamp(0, 100),
                label: format!("{}{}", self.energy, text("eco_energy_unit")),
            },
            place_label: text(if self.is_traveling {
                "eco_traveling_to"
            } else {
                "eco_location_at"
            }),
            place: self
                .travel_destination
                .clone()
                .unwrap_or_else(|| text("eco_wild_lands")),
            is_traveling: self.is_traveling,
            guild: self.rpg_guild.as_ref().map(|guild| Gear {
                emoji: pieces(guild.emoji.as_deref().unwrap_or_default()),
                label: guild.name.clone(),
                is_missing: false,
            }),
            edit: String::new(),
            inventory: String::new(),
        }
    }

    fn edited(&self, known: &Known, closes_to: String) -> Edited {
        let currency = [("currency", known.config.currency_name.as_str())];
        let figure = |name: &'static str, label: String, value, min| Figure {
            id: format!("player-{name}"),
            name,
            label,
            value,
            min,
        };
        Edited {
            title: text_with("eco_modal_edit_player", &[("name", self.name())]),
            saves: format!("{}/players/{}/save", known.home, self.user_id),
            figures: vec![
                figure(
                    "balance",
                    text_with("eco_balance_currency", &currency),
                    self.balance,
                    0,
                ),
                figure("level", text("eco_rpg_level"), self.level, 1),
                figure("xp", text("eco_xp"), self.xp, 0),
                figure("health", text("eco_hp"), self.health, 0),
                figure("energy", text("eco_energy_pct"), self.energy, 0),
                figure("attack", text("eco_atk"), self.attack, 0),
                figure("defense", text("eco_def"), self.defense, 0),
                figure("speed", text("eco_spd"), self.speed, 0),
                figure("maxHealth", text("eco_max_hp"), self.max_health, 1),
                figure("statPoints", text("eco_stat_points"), self.stat_points, 0),
                figure(
                    "skillPoints",
                    text("eco_skill_points"),
                    self.skill_points,
                    0,
                ),
            ],
            closes_to,
        }
    }
}

impl Gear {
    fn worn(
        worn: Option<&Worn>,
        usual: &str,
        missing: &str,
        label: impl Fn(&Worn) -> String,
    ) -> Self {
        match worn {
            Some(worn) => {
                let emoji = worn.emoji.as_deref().filter(|emoji| !emoji.is_empty());
                Self {
                    emoji: pieces(emoji.unwrap_or(usual)),
                    label: label(worn),
                    is_missing: false,
                }
            }
            None => Self {
                emoji: Vec::new(),
                label: text(missing),
                is_missing: true,
            },
        }
    }
}

impl Held {
    fn row(&self, home: &str, user_id: &str) -> HeldRow {
        let removal = |quantity: i64| {
            let mut question = text_with(
                "eco_inventory_remove_confirm",
                &[("quantity", &number(quantity)), ("item", &self.item.name)],
            );
            if self.equipped && quantity >= self.quantity {
                question = format!(
                    "{question}\n\n{}",
                    text("eco_inventory_remove_equipped_hint")
                );
            }
            Removal {
                address: format!(
                    "{home}/players/{user_id}/items/{}/take/{quantity}",
                    self.item_id
                ),
                question,
            }
        };
        HeldRow {
            name: self.item.name.clone(),
            emoji: pieces(&self.item.emoji),
            quantity: format!("x{}", number(self.quantity)),
            kind: self.item.kind.clone(),
            is_worn: self.equipped,
            upgrade: (self.upgrade > 0).then(|| format!("+{}", self.upgrade)),
            removes: removal(1),
            removes_all: (self.quantity > 1).then(|| removal(self.quantity)),
        }
    }
}
