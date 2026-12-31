//! The catalog of the items: all of them, what they are worth and where to get them.
mod list;
mod sheet;
mod texts;

pub use self::list::CatalogScreen;

use self::sheet::ItemPage;
use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};

/// What `rpg:nav:` calls it.
pub const CATALOG: &str = "itembook";
const OPEN: &str = "itemopen";
const FILTER_KIND: &str = "itembookcat";
const FILTER_SOURCE: &str = "itembooksrc";

/// `false` for a button that isn't about the catalog.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map(String::as_str);
    let first = route.part(0);
    // A list and a sheet both carry the filters and the page after their first part.
    let place = CatalogScreen::at(route.part(1), route.part(2), route.number(3));
    match route.action {
        "nav" if first == Some(CATALOG) => place.show(seat).await?,
        OPEN => {
            let item_id = first.unwrap_or_default();
            let back = place;
            ItemPage { item_id, back }.show(seat).await?;
        }
        // Another filter starts again from the first page.
        FILTER_KIND => CatalogScreen::at(chosen, first, 0).show(seat).await?,
        FILTER_SOURCE => CatalogScreen::at(first, chosen, 0).show(seat).await?,
        _ => return Ok(false),
    }
    Ok(true)
}
