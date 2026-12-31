//! The shop: a page of items, each with its own button, and a filter by type.
use runique::prelude::*;

use super::{
    CATEGORY, OPEN, SHOP,
    stall::{Stall, Stalls},
};
use crate::bag_screens::{item_texts::ItemTexts, pages::Paged};
use base_discord::requests::messages::{
    Embed,
    components::{Accessory, Button, Component, Style, Text},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use discord_shared::screens::embeds;
use entities_games::{
    rpg_inventory_item::{Column as Owned, Entity as OwnedItems},
    rpg_item::Model as Item,
};
use guild_adventures::shops::discounted;
use guild_progression::{players::Playing, refusals::Stopped};

const ON_A_PAGE: usize = 6;
const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 120;

const ALL: &str = "ALL";
const CATEGORIES: [&str; 7] = [
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "MATERIAL",
    "SCROLL",
    "QUEST",
];

/// A place in the shop, which the buttons of a sheet carry to come back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopScreen {
    category: &'static str,
    page: i32,
}

/// The first page of all of it.
impl Default for ShopScreen {
    fn default() -> Self {
        Self::at(None, 0)
    }
}

impl ShopScreen {
    /// The place a button names: a category nobody knows is all of them.
    pub fn at(category: Option<&str>, page: i32) -> Self {
        let known = CATEGORIES
            .into_iter()
            .find(|known| Some(*known) == category);
        Self {
            category: known.unwrap_or(ALL),
            page: Ord::max(0, page),
        }
    }

    /// The button that leads back here.
    pub(super) fn id(self, seat: &Seat<'_>) -> String {
        let page = self.page.to_string();
        Rpg::id(seat, "nav", &[SHOP, self.category, &page])
    }

    /// A button about an item, and back here after it.
    pub(super) fn id_for(self, seat: &Seat<'_>, action: &str, about: &[&str]) -> String {
        let page = self.page.to_string();
        Rpg::id(seat, action, &[about, &[self.category, &page]].concat())
    }

    fn category_label(self, seat: &Seat<'_>) -> String {
        if self.category == ALL {
            seat.said("rpg_shop_cat_all")
        } else {
            seat.kind_label(self.category)
        }
    }
}

impl Screen for ShopScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let home = Rpg::home_row(seat);
        if !seat.settings().shop_enabled {
            let title = seat.said("rpg_shop_disabled_title");
            let why = seat.said("rpg_shop_disabled_desc");
            let embed = embeds::failure(seat.call.lang, &title, why).await;
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        }
        let stall = seat.stall().await?;
        if stall.items.is_empty() {
            let embed = Embed {
                title: seat.said("rpg_shop_title"),
                description: Some(seat.said("rpg_shop_empty")),
                color: colors::TRADE,
                ..Embed::default()
            };
            return Ok(View::of_embeds(vec![embed]).with_rows([home]));
        }

        let is_sold = |category: &str| stall.items.iter().any(|item| item.kind == category);
        let categories: Vec<&'static str> = CATEGORIES
            .into_iter()
            .filter(|category| is_sold(category))
            .collect();
        let category = if categories.contains(&self.category) {
            self.category
        } else {
            ALL
        };
        let mut items: Vec<&Item> = stall
            .items
            .iter()
            .filter(|item| category == ALL || item.kind == category)
            .collect();
        // What can be used right now comes first.
        items.sort_by_key(|item| {
            let is_out_of_reach = stall.player.level < item.level_required;
            (is_out_of_reach, item.level_required, item.price)
        });
        let page = items.page(self.page, ON_A_PAGE);
        let here = Self {
            category,
            page: page.number,
        };

        let mut parts = vec![
            Component::text(here.header(seat, &stall, page.count)),
            Component::separator(true),
        ];
        let owned = owned_among(seat.db(), &stall.player.id, page.shown).await?;
        for item in page.shown {
            let count = owned.get(&item.id).copied().unwrap_or_default();
            parts.push(here.line(seat, &stall, item, count));
        }

        let mut rows = Vec::with_capacity(3);
        if categories.len() > 1 {
            rows.push(here.categories_row(seat, &categories));
        }
        if page.count > 1 {
            let turning = |page: i32, icon: &str, label: &str| {
                Button::new(
                    Style::Secondary,
                    Self { page, ..here }.id(seat),
                    seat.said(label),
                )
                .with_emoji(&seat.emojis.icon(icon))
            };
            let before = turning(page.number - 1, "rpgPrev", "rpg_shop_prev");
            let after = turning(page.number + 1, "rpgNext", "rpg_shop_next");
            rows.push(Component::buttons(vec![
                before.disabled(page.number == 0),
                after.disabled(page.number >= page.count - 1),
            ]));
        }
        rows.push(home);
        Ok(View::of_parts(colors::TRADE, parts).with_rows(rows))
    }
}

/// How many of each item of a page the player has.
async fn owned_among(
    db: &ADb,
    profile_id: &str,
    items: &[&Item],
) -> Result<HashMap<String, i32>, DbErr> {
    let ids = items.iter().map(|item| item.id.as_str());
    let owned: Vec<(String, i32)> = OwnedItems::find()
        .filter(Owned::RpgProfileId.eq(profile_id))
        .filter(Owned::ItemId.is_in(ids))
        .select_only()
        .columns([Owned::ItemId, Owned::Quantity])
        .into_tuple()
        .all(db)
        .await?;
    Ok(owned.into_iter().collect())
}

impl ShopScreen {
    fn header(self, seat: &Seat<'_>, stall: &Stall, page_count: i32) -> String {
        let icon = seat.emojis.icon("rpgShop");
        let title = seat.said("rpg_shop_title");
        let place = seat.said_with(
            "rpg_shop_header",
            &[
                ("balance", &stall.player.balance.to_string()),
                ("emoji", &seat.settings().currency_emoji),
                ("category", &self.category_label(seat)),
                ("page", &(self.page + 1).to_string()),
                ("pages", &page_count.to_string()),
            ],
        );
        let mut header = format!("### {icon} {title}\n{place}");
        if stall.discount > 0.0 {
            let percent = (stall.discount * 100.0).round().to_string();
            header.push('\n');
            header.push_str(&seat.said_with("rpg_shop_guild_discount", &[("percent", &percent)]));
        }
        header
    }

    /// An item: what it costs, what it does, what keeps it out of reach.
    fn line(self, seat: &Seat<'_>, stall: &Stall, item: &Item, owned: i32) -> Component {
        let (level, asked) = (stall.player.level, item.level_required);
        let is_usable = level >= asked;
        let is_affordable = stall.player.balance >= discounted(item.price, stall.discount);
        let marker = if is_usable && is_affordable {
            "success"
        } else {
            "lock"
        };
        let mut price = format!(
            "{} {}",
            seat.emojis.icon(marker),
            seat.price_of(item, stall.discount)
        );
        if owned != 0 {
            price.push_str(&seat.said_number("rpg_shop_owned", "count", owned));
        }
        let mut lines = vec![
            format!(
                "**{} {}** {}",
                seat.emojis.item_kind(&item.kind),
                item.name.shortened(LONGEST_NAME),
                seat.emojis.rarity(&item.rarity)
            ),
            price,
        ];
        let effects = seat.effects_of(item);
        if !effects.is_empty() {
            lines.push(effects);
        }
        if asked > 0 {
            let told = if is_usable {
                seat.said_number("rpg_item_level_required", "level", asked)
            } else {
                let (asked, level) = (asked.to_string(), level.to_string());
                let values = [("level", asked.as_str()), ("current", level.as_str())];
                seat.said_with("rpg_shop_level_locked", &values)
            };
            lines.push(format!("-# {told}"));
        }
        let description = item.description.trim();
        if !description.is_empty() {
            lines.push(format!("-# {}", description.shortened(LONGEST_DESCRIPTION)));
        }

        // The button stays on what they can't afford: the sheet says what is missing.
        let style = if is_affordable {
            Style::Success
        } else {
            Style::Secondary
        };
        let open = self.id_for(seat, OPEN, &[&item.id]);
        let open = Button::new(style, open, seat.said("rpg_shop_item_open"))
            .with_emoji(&seat.emojis.icon("rpgShop"));
        Component::section(vec![Text::new(lines.join("\n"))], Accessory::Button(open))
    }

    fn categories_row(self, seat: &Seat<'_>, categories: &[&'static str]) -> Component {
        let categories = categories.iter().copied();
        let choices = std::iter::once(ALL).chain(categories).map(|category| {
            let emoji = if category == ALL {
                seat.emojis.icon("rpgBag")
            } else {
                seat.emojis.item_kind(category)
            };
            Choice {
                label: Self { category, page: 0 }.category_label(seat),
                value: category.to_string(),
                emoji: emoji.as_emoji(),
                is_chosen: category == self.category,
                ..Choice::default()
            }
        });
        let asked = Asked::one(
            Rpg::id(seat, CATEGORY, &[]),
            seat.said("rpg_shop_cat_placeholder"),
        );
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }
}
