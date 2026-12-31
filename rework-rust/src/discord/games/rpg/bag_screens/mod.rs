//! The bag and the sheet of an item.
pub mod bag;
pub mod comparison;
mod drinks;
pub mod item_texts;
mod lines;
pub mod pages;
mod sheet;
pub mod title_menu;
pub mod worn;

pub use self::bag::BagScreen;

use runique::prelude::EntityTrait;

use self::{drinks::Drinks, sheet::ItemSheet};
use discord_game_screens::{Piece, Route, Screen, Seat, potions::DRINK};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_games::rpg_item::Entity as Items;
use guild_adventures::bag_uses::{
    salvage::Salvage,
    selling::Sale,
    toggle_favorite,
    wearing::{Which, toggle},
};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// What `rpg:nav:` calls the bag.
pub const INVENTORY: &str = "inventory";
const OPEN: &str = "invopen";
const TOGGLE: &str = "invtoggle";

/// Where the buttons that come back to the bag carry the copy.
const COPY_AT: usize = 3;

/// What a button says of the piece it is for: the item first, the copy further on.
trait NamesPiece {
    fn piece(&self, copy_at: usize) -> Option<Piece<'_>>;

    /// The item of the piece, asked to the bag when only the copy is named.
    fn item_of(
        &self,
        seat: &Seat<'_>,
        copy_at: usize,
    ) -> impl Future<Output = Result<String, Stopped>> + Send;
}

impl NamesPiece for Route<'_> {
    fn piece(&self, copy_at: usize) -> Option<Piece<'_>> {
        Piece::read(self.part(0), self.part(copy_at))
    }

    async fn item_of(&self, seat: &Seat<'_>, copy_at: usize) -> Result<String, Stopped> {
        let found = match self.piece(copy_at) {
            Some(piece) => {
                let player = seat.player().await?;
                piece.found_in(seat.db(), &player).await?
            }
            None => None,
        };
        let found = found.map(|(item_id, _)| item_id);
        found.ok_or_else(|| Refusal::of("rpg_err_copy_gone", &[]).into())
    }
}

/// `false` for a button that isn't about the bag.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map(String::as_str);
    let back = BagScreen::at(route.part(1), route.number(2));
    match route.action {
        "nav" if route.part(0) == Some(INVENTORY) => back.show(seat).await?,
        "invcat" => BagScreen::at(chosen, 0).show(seat).await?,
        OPEN => sheet_of(route, back).show(seat).await?,
        TOGGLE => {
            let done = toggled(seat, route).await;
            BagScreen::default().show_done(seat, done).await?;
        }
        "invtoggleselect" => {
            let done = change(seat, chosen.unwrap_or_default(), Which::Usual).await;
            BagScreen::default().show_done(seat, done).await?;
        }
        "invuse2" => {
            let done = seat.drink(route.part(0).unwrap_or_default()).await;
            BagScreen::default().show_done(seat, done).await?;
        }
        "invsell" => back.show_done(seat, sold(seat, route).await).await?,
        "invsalvage" => back.show_done(seat, salvaged(seat, route).await).await?,
        "invfav" => match favorite(seat, route).await {
            Ok(()) => sheet_of(route, back).show(seat).await?,
            Err(why) => seat.refuse(why).await?,
        },
        DRINK => drinks::from_menu(seat, pressed, route).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn sheet_of<'a>(route: &'a Route<'_>, back: BagScreen) -> ItemSheet<'a> {
    ItemSheet {
        piece: route.piece(COPY_AT),
        back,
    }
}

async fn toggled(seat: &Seat<'_>, route: &Route<'_>) -> Result<String, Stopped> {
    let item_id = route.item_of(seat, 1).await?;
    let which = match route.piece(1) {
        Some(Piece::Copy(copy_id)) => Which::Copy(copy_id),
        // The first buttons named no copy at all.
        _ if route.part(1).is_none() => Which::Usual,
        _ => Which::Plain,
    };
    change(seat, &item_id, which).await
}

async fn change(seat: &Seat<'_>, item_id: &str, which: Which<'_>) -> Result<String, Stopped> {
    let toggled = toggle(seat, item_id, which).await?;
    let item = toggled.item;
    Ok(if toggled.is_worn {
        let values = [("item", item.name.as_str()), ("type", item.kind.as_str())];
        seat.said_with("rpg_item_equipped_desc", &values)
    } else {
        seat.said_with("rpg_item_unequipped_desc", &[("item", &item.name)])
    })
}

async fn favorite(seat: &Seat<'_>, route: &Route<'_>) -> Result<(), Stopped> {
    let item_id = route.item_of(seat, COPY_AT).await?;
    Ok(toggle_favorite(seat, &item_id).await?)
}

/// The copy a button names, `None` for a plain one.
fn copy_named(piece: Option<Piece<'_>>) -> Option<&str> {
    match piece {
        Some(Piece::Copy(copy_id)) => Some(copy_id),
        _ => None,
    }
}

async fn sold(seat: &Seat<'_>, route: &Route<'_>) -> Result<String, Stopped> {
    let item_id = route.item_of(seat, COPY_AT).await?;
    let sale = Sale {
        item_id: &item_id,
        copy_id: copy_named(route.piece(COPY_AT)),
        least_owned: None,
    };
    let sold = sale.conclude(seat).await?;
    let price = sold.price.to_string();
    let values = [("item", sold.item.name.as_str()), ("price", price.as_str())];
    Ok(seat.said_with("rpg_sell_success_desc", &values))
}

async fn salvaged(seat: &Seat<'_>, route: &Route<'_>) -> Result<String, Stopped> {
    let item_id = route.item_of(seat, COPY_AT).await?;
    let Some(item) = Items::find_by_id(&item_id).one(seat.db()).await? else {
        return Err(Refusal::of("rpg_err_salvage_impossible", &[]).into());
    };
    let salvage = Salvage {
        item: &item,
        copy_id: copy_named(route.piece(COPY_AT)),
    };
    let materials: Vec<String> = salvage
        .conclude(seat)
        .await?
        .iter()
        .map(|(material, quantity)| format!("{} {quantity} × {}", material.emoji, material.name))
        .collect();
    let materials = materials.join(", ");
    let values = [
        ("item", item.name.as_str()),
        ("materials", materials.as_str()),
    ];
    Ok(seat.said_with("rpg_salvage_success_desc", &values))
}
