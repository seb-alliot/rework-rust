//! The sheet of an item of the bag: all it is worth, and what can be done with it.
use runique::prelude::EntityTrait;

use super::{
    TOGGLE,
    bag::BagScreen,
    comparison::Compares,
    item_texts::{ItemTexts, enchantment_names, named},
    lines::kind_tag,
};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Piece, Rpg, Screen, Seat, View, icons::colors,
};
use discord_shared::screens::embeds;
use entities_games::rpg_item::{Entity as Items, Model as Item};
use guild_adventures::bag_uses::{
    salvage::{Material, materials_of},
    selling::resale_price,
};
use guild_progression::{
    players::{
        Playing,
        bag::Bag,
        copies::{Copies, Progression},
        slots::{Slot, Wears},
    },
    refusals::Stopped,
};

const LONGEST_TITLE: usize = 256;

pub(super) struct ItemSheet<'a> {
    /// `None` for a button that names nothing any more.
    pub(super) piece: Option<Piece<'a>>,
    pub(super) back: BagScreen,
}

/// How the player stands with the piece.
struct Standing {
    /// It is the one worn.
    is_worn: bool,
    /// Neither it nor another copy of the same item is worn, and their level is too low.
    is_out_of_reach: bool,
    /// It is the only one left, and it is worn.
    is_kept: bool,
    is_favorite: bool,
}

impl Screen for ItemSheet<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let db = seat.db();
        let player = seat.player().await?;
        let Some(piece) = self.piece else {
            return Ok(gone(seat).await);
        };
        let Some((item_id, progression)) = piece.found_in(db, &player).await? else {
            return Ok(gone(seat).await);
        };
        let held = player.held(db, &item_id).await?;
        let Some(item) = Items::find_by_id(&item_id).one(db).await? else {
            return Ok(gone(seat).await);
        };
        if held.quantity == 0 || (progression.is_none() && held.plain == 0) {
            return Ok(gone(seat).await);
        }
        let copies = player.copies(db, Some(&[item_id.as_str()])).await?;
        let item_is_worn = player.slot_of(&item_id).is_some();
        let is_worn = item_is_worn
            && match piece {
                Piece::Copy(id) => copies.iter().any(|copy| copy.equipped && copy.id == id),
                Piece::Plain(_) => !held.is_worn_forged,
            };
        let favorites = player.favorite_item_ids.as_deref().unwrap_or_default();
        let standing = Standing {
            is_worn,
            is_out_of_reach: !item_is_worn && player.level < item.level_required,
            is_kept: is_worn && (progression.is_some() || held.plain <= 1),
            is_favorite: favorites.contains(&item_id),
        };

        let blank = Progression::default();
        let worked_on = progression.as_ref().unwrap_or(&blank);
        let mut title = named(&item, worked_on.upgrade, |level| format!(" +{level}"));
        if !copies.is_empty() {
            title.push_str(&kind_tag(seat, progression.as_ref()).replace('*', ""));
        }
        let count = if progression.is_some() { 1 } else { held.plain };
        let mut fields = vec![
            (
                seat.said("rpg_item_field_type"),
                seat.rarity_and_kind(&item),
                true,
            ),
            (
                seat.said("rpg_item_field_level"),
                level_asked(seat, &item, player.level),
                true,
            ),
            (
                seat.said("rpg_item_field_quantity"),
                format!("**{count}**"),
                true,
            ),
        ];
        let numbers = seat.numbers_of(&item);
        if !numbers.is_empty() {
            fields.push((seat.said("rpg_item_field_stats"), numbers, false));
        }
        if !is_worn {
            fields.extend(seat.comparison(&player, &item, worked_on).await?);
        }
        if let Some(progression) = &progression {
            fields.push((
                seat.said("rpg_item_field_progress"),
                worked_on_text(seat, progression),
                false,
            ));
        }
        let prices = [
            ("price", item.price.to_string()),
            ("sell", resale_price(&item).to_string()),
        ];
        let prices = prices
            .each_ref()
            .map(|(name, price)| (*name, price.as_str()));
        fields.push((
            seat.said("rpg_item_field_value"),
            seat.said_with("rpg_item_value_line", &prices),
            false,
        ));
        let materials = materials_of(seat, &item).await?;
        if let Some(materials) = &materials {
            fields.push((
                seat.said("rpg_item_field_salvage"),
                listed(materials),
                false,
            ));
        }
        let embed = Embed {
            title: title.shortened(LONGEST_TITLE),
            description: Some(format!("*{}*", item.description)),
            color: colors::HUB,
            fields,
            ..Embed::default()
        };
        let rows = self.rows(seat, &item, piece, &standing, materials.is_some());
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

async fn gone(seat: &Seat<'_>) -> View {
    let title = seat.said("rpg_inventory_title");
    let why = seat.said("rpg_inventory_item_gone");
    let embed = embeds::failure(seat.call.lang, &title, why).await;
    View::of_embeds(vec![embed]).with_rows([Rpg::home_row(seat)])
}

fn level_asked(seat: &Seat<'_>, item: &Item, level: i32) -> String {
    let asked = item.level_required;
    if asked <= 0 {
        return seat.said("rpg_item_level_none");
    }
    if level >= asked {
        return format!("**{asked}**");
    }
    let own = seat.said_number("rpg_item_level_short", "level", level);
    format!("⚠️ **{asked}** {own}")
}

fn worked_on_text(seat: &Seat<'_>, progression: &Progression) -> String {
    let mut parts = Vec::with_capacity(2);
    if progression.upgrade > 0 {
        let level = progression.upgrade;
        parts.push(seat.said_number("rpg_item_field_upgrade_value", "level", level));
    }
    if !progression.enchantments.is_empty() {
        parts.push(enchantment_names(&progression.enchantments, " · "));
    }
    parts.join("\n")
}

fn listed(materials: &[Material]) -> String {
    let lines: Vec<String> = materials
        .iter()
        .map(|material| format!("{} × {}", material.quantity, material.name))
        .collect();
    lines.join("\n")
}

impl ItemSheet<'_> {
    fn rows(
        &self,
        seat: &Seat<'_>,
        item: &Item,
        piece: Piece<'_>,
        standing: &Standing,
        is_salvageable: bool,
    ) -> [Component; 2] {
        let id = |action: &str| self.back.id_for(seat, action, piece);
        let mut buttons = Vec::with_capacity(5);
        if item.kind == "POTION" {
            let looks = ("rpgPotion", "rpg_inventory_drink_btn");
            buttons.push(Rpg::button(
                seat,
                Style::Success,
                looks,
                "invuse2",
                &[&item.id],
            ));
        } else if Slot::for_item(&item.kind).is_some() {
            let (style, label) = if standing.is_worn {
                (Style::Secondary, "rpg_inventory_unequip_btn")
            } else {
                (Style::Success, "rpg_inventory_equip_btn")
            };
            let toggle = Rpg::id(seat, TOGGLE, &[piece.item_part(), piece.copy_part()]);
            // Greyed rather than left out: it says why the item can't be worn yet.
            let toggle = Button::new(style, toggle, seat.said(label))
                .with_emoji(&seat.emojis.item_kind(&item.kind))
                .disabled(standing.is_out_of_reach);
            buttons.push(toggle);
        }
        let price = resale_price(item);
        let sell = seat.said_number("rpg_inventory_sell_btn", "price", price);
        let sell = Button::new(Style::Danger, id("invsell"), sell)
            .with_emoji(&seat.emojis.icon("rpgSell"));
        buttons.push(sell.disabled(standing.is_kept));
        if is_salvageable {
            let salvage = seat.said("rpg_inventory_salvage_btn");
            let salvage = Button::new(Style::Secondary, id("invsalvage"), salvage)
                .with_emoji(&seat.emojis.icon("rpgCraft"));
            buttons.push(salvage.disabled(standing.is_kept));
        }
        let (style, label) = if standing.is_favorite {
            (Style::Primary, "rpg_inventory_unfavorite_btn")
        } else {
            (Style::Secondary, "rpg_inventory_favorite_btn")
        };
        buttons.push(Button::new(style, id("invfav"), seat.said(label)).with_emoji("⭐"));
        let back = seat.said("rpg_inventory_back_to_bag");
        let back = Button::new(Style::Secondary, self.back.id(seat), back);
        buttons.push(back.with_emoji(&seat.emojis.icon("rpgBack")));

        // The market is still the TypeScript bot's: it finds a copy by its name alone.
        let copy = match piece {
            Piece::Copy(copy_id) => copy_id,
            Piece::Plain(_) => "-",
        };
        let owner = seat.user_id();
        let market = Button::new(
            Style::Primary,
            format!("mkt:sellsetup:{owner}:{}:{copy}", piece.item_part()),
            seat.said("rpg_inventory_market_btn"),
        )
        .with_emoji(&seat.emojis.icon("rpgShop"))
        .disabled(standing.is_kept);
        [
            Component::buttons(buttons),
            Component::buttons(vec![market]),
        ]
    }
}
