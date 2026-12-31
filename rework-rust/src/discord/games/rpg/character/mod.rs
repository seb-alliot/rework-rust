//! What a player makes of their character: its numbers, its class, its title, its tree.
mod class_menu;
mod sheet;
mod skill_tree;

pub use self::{sheet::CharacterScreen, skill_tree::SkillTreeScreen};

use crate::bag_screens::{
    BagScreen,
    title_menu::{FROM_BAG, NO_TITLE, WEAR_TITLE},
};
use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_adventures::character::points::Number;
use guild_progression::{
    players::{Playing, titles::Titles},
    refusals::Stopped,
};

/// What `rpg:nav:` calls them.
pub const CHARACTER: &str = "character";
pub const SKILL_TREE: &str = "skilltree";
const SPEND_POINT: &str = "allocstat";
const CHOOSE_CLASS: &str = "classselect";
const LEARN: &str = "skillbuy";
const RESPEC: &str = "skillrespec";

/// `false` for a button that isn't about the character.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map_or("", String::as_str);
    match (route.action, route.part(0)) {
        ("nav", Some(CHARACTER)) => CharacterScreen.show(seat).await?,
        ("nav", Some(SKILL_TREE)) => SkillTreeScreen.show(seat).await?,
        (SPEND_POINT, number) => {
            if let Some(number) = number.and_then(Number::named) {
                let done = sheet::point_spent(seat, number).await;
                CharacterScreen.show_done(seat, done).await?;
            }
        }
        (CHOOSE_CLASS, _) => {
            let done = class_menu::chosen(seat, chosen).await;
            CharacterScreen.show_done(seat, done).await?;
        }
        (LEARN, _) => {
            let done = skill_tree::learnt(seat, chosen).await;
            SkillTreeScreen.show_done(seat, done).await?;
        }
        (RESPEC, _) => {
            let done = skill_tree::emptied(seat).await;
            SkillTreeScreen.show_done(seat, done).await?;
        }
        (WEAR_TITLE, origin) => {
            let done = title_worn(seat, chosen).await;
            if origin == Some(FROM_BAG) {
                BagScreen::default().show_done(seat, done).await?;
            } else {
                CharacterScreen.show_done(seat, done).await?;
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

async fn title_worn(seat: &Seat<'_>, chosen: &str) -> Result<String, Stopped> {
    let player = seat.player().await?;
    let title_id = Some(chosen).filter(|id| *id != NO_TITLE);
    let worn = player.wear_title(seat.db(), title_id).await?;
    Ok(worn.map_or_else(
        || seat.said("rpg_character_title_removed"),
        |title| seat.said_with("rpg_character_title_equipped", &[("title", &title.name)]),
    ))
}
