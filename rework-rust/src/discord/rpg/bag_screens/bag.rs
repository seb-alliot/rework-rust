//! The bag: what is worn, then what is carried, a page at a time.
use runique::prelude::HashSet;

use super::{
    INVENTORY, OPEN,
    item_texts::ItemTexts,
    lines::{lines_of, sort},
    pages::Paged,
    title_menu::{FROM_BAG, TitleMenu},
    worn,
};
use base_discord::requests::messages::{
    components::{Accessory, Button, Component, Style, Text},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Piece, Rpg, Screen, Seat, View, icons::colors,
};
use guild_adventures::bag_uses::contents;
use guild_progression::{
    players::{Playing, copies::Copies, titles::Titles},
    refusals::Stopped,
};

/// A section for each line: more of them wouldn't fit in a message.
const ON_A_PAGE: usize = 6;
const LONGEST_LINE: usize = 600;

pub(crate) const ALL: &str = "all";
pub(crate) const CATEGORIES: [&str; 7] = [
    ALL,
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "SCROLL",
    "MATERIAL",
];

/// A place in the bag, which the buttons of a sheet carry to come back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BagScreen {
    category: &'static str,
    page: i32,
}

/// The first page of all of it.
impl Default for BagScreen {
    fn default() -> Self {
        Self::at(None, 0)
    }
}

impl BagScreen {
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
        Rpg::id(seat, "nav", &[INVENTORY, self.category, &page])
    }

    /// A button about a piece, and back here after it.
    pub(super) fn id_for(self, seat: &Seat<'_>, action: &str, piece: Piece<'_>) -> String {
        let page = self.page.to_string();
        let mut rest = vec![piece.item_part(), self.category, &page];
        if let Piece::Copy(copy_id) = piece {
            rest.push(copy_id);
        }
        Rpg::id(seat, action, &rest)
    }

    pub(crate) fn category_label(seat: &Seat<'_>, category: &str) -> String {
        if category == ALL {
            seat.said("rpg_inventory_cat_all")
        } else {
            seat.kind_label(category)
        }
    }

    fn categories_row(self, seat: &Seat<'_>) -> Component {
        let choices = CATEGORIES.into_iter().map(|category| Choice {
            label: Self::category_label(seat, category),
            value: category.to_string(),
            is_chosen: category == self.category,
            ..Choice::default()
        });
        let asked = Asked::one(
            Rpg::id(seat, "invcat", &[]),
            seat.said("rpg_inventory_category_placeholder"),
        );
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }
}

impl Screen for BagScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let db = seat.db();
        let player = seat.player().await?;
        let bag = contents(db, &player).await?;
        let copies = player.copies(db, None).await?;
        let titles = player.owned_titles(db).await?;
        let title_id = player.active_title_id.as_deref();

        let count: i64 = bag.iter().map(|(_, quantity)| i64::from(*quantity)).sum();
        let summary = seat.said_with(
            "rpg_inventory_summary",
            &[
                ("count", &count.to_string()),
                ("balance", &player.balance.to_string()),
                ("emoji", &seat.settings().currency_emoji),
            ],
        );
        let icon = seat.emojis.icon("rpgBag");
        let head = seat.said("rpg_inventory_title");
        let mut parts = vec![
            Component::text(format!("## {icon} {head}\n{summary}")),
            Component::separator(true),
        ];

        let equipment = worn::equipment(seat, &player, &bag, &copies);
        let title_line = (!titles.is_empty()).then(|| {
            let mut titles = titles.iter().map(|(title, _)| title);
            let title = titles.find(|title| Some(title.id.as_str()) == title_id);
            worn::title_line(seat, title)
        });
        let block = worn::block(seat, title_line, &equipment.written);
        parts.push(Component::text(block));
        parts.push(Component::separator(true));

        let category = Some(self.category).filter(|category| *category != ALL);
        let mut lines = lines_of(&bag, &copies, &player, category);
        let favorites = player.favorite_item_ids.iter().flatten();
        let favorites: HashSet<&str> = favorites.map(String::as_str).collect();
        sort(&mut lines, &favorites);
        let page = lines.page(self.page, ON_A_PAGE);
        let here = Self {
            page: page.number,
            ..*self
        };
        parts.push(Component::text(format!(
            "### {} — {} ({})",
            seat.said("rpg_inventory_field_bag"),
            Self::category_label(seat, self.category),
            lines.len(),
        )));
        if lines.is_empty() {
            let empty = seat.said("rpg_inventory_empty_desc");
            parts.push(Component::text(format!("*{empty}*")));
        }
        for line in page.shown {
            let is_favorite = favorites.contains(line.item.id.as_str());
            let written = line.written(seat, player.level, is_favorite);
            let open = Button::new(
                Style::Primary,
                here.id_for(seat, OPEN, line.piece()),
                seat.said("rpg_inventory_open_btn"),
            );
            parts.push(Component::section(
                vec![Text::new(written.shortened(LONGEST_LINE))],
                Accessory::Button(open),
            ));
        }

        let mut rows = Vec::with_capacity(4);
        if !equipment.worn.is_empty() {
            let asked = Asked::one(
                Rpg::id(seat, "invtoggleselect", &[]),
                seat.said("rpg_inventory_unequip_placeholder"),
            );
            rows.push(Component::menu(Menu::of_choices(asked, equipment.worn)));
        }
        rows.extend(seat.titles_row(&titles, title_id, FROM_BAG));
        rows.push(here.categories_row(seat));
        rows.push(Rpg::pages_row(seat, page.number, page.count, |page| {
            Self { page, ..here }.id(seat)
        }));
        Ok(View::of_parts(colors::HUB, parts).with_rows(rows))
    }
}
