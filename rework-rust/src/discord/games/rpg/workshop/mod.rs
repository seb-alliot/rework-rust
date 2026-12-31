//! The workshop: the recipes, the forge and the altar.
mod altar;
mod forge;
mod recipes;

pub use self::{altar::AltarScreen, forge::ForgeScreen, recipes::CraftScreen};

use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_progression::players::slots::Slot;

/// What `rpg:nav:` calls them. The menu of the recipes has the name of its screen.
pub const CRAFT: &str = "craft";
pub const FORGE: &str = "forge";
pub const ALTAR: &str = "enchant";
const UPGRADE: &str = "upgrade";
const PICK: &str = "enchantpick";
const ENGRAVE: &str = "enchantapply";
const ERASE: &str = "enchantremove";

/// `false` for a button that is about none of them.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map_or("", String::as_str);
    match (route.action, route.part(0)) {
        ("nav", Some(CRAFT)) => CraftScreen.show(seat).await?,
        ("nav", Some(FORGE)) => ForgeScreen.show(seat).await?,
        ("nav", Some(ALTAR)) => AltarScreen::default().show(seat).await?,
        (CRAFT, _) => {
            let done = recipes::crafted(seat, chosen).await;
            CraftScreen.show_done(seat, done).await?;
        }
        (UPGRADE, slot) => {
            if let Some(slot) = slot.and_then(Slot::named) {
                let done = forge::forged(seat, slot).await;
                ForgeScreen.show_done(seat, done).await?;
            }
        }
        (PICK, _) => {
            let chosen = Some(chosen);
            AltarScreen { chosen }.show(seat).await?;
        }
        (ENGRAVE, slot) => {
            let slot = slot.and_then(Slot::named);
            let scroll_id = route.part(1).filter(|id| !id.is_empty());
            if let Some((slot, scroll_id)) = slot.zip(scroll_id) {
                let done = altar::engraved(seat, slot, scroll_id).await;
                AltarScreen::default().show_done(seat, done).await?;
            }
        }
        (ERASE, _) => {
            let (slot, enchantment_id) = chosen.split_once(':').unwrap_or_default();
            if let Some(slot) = Slot::named(slot).filter(|_| !enchantment_id.is_empty()) {
                let done = altar::erased(seat, slot, enchantment_id).await;
                AltarScreen::default().show_done(seat, done).await?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
