//! Fishing and the book of the fish (`handleFishClaim` and `buildFishBookView` of
//! `rpgPanelService.ts`).
mod book;
mod catching;
mod texts;

pub use self::book::FishBookScreen;

use base_discord::requests::messages::components::{Button, Style};
use discord_game_screens::{Panel, Route, Rpg, Screen, Seat};
use discord_shared::checks::failures::Failed;

/// What `rpg:nav:` calls the book.
pub const FISH_BOOK: &str = "fishbook";
const CAST: &str = "fish";

/// `false` for a button that is about neither.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match (route.action, route.part(0)) {
        ("nav", Some(FISH_BOOK)) => FishBookScreen.show(seat).await?,
        (CAST, _) => catching::fish(seat).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn cast_button(seat: &Seat<'_>) -> Button {
    let looks = ("rpgFish", "rpg_hub_btn_fish");
    Rpg::button(seat, Style::Success, looks, CAST, &[])
}

fn book_button(seat: &Seat<'_>) -> Button {
    let looks = ("rpgBestiary", "rpg_hub_btn_fishbook");
    Rpg::button(seat, Style::Primary, looks, "nav", &[FISH_BOOK])
}
