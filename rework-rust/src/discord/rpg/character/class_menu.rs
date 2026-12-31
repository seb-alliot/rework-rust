//! The menu of the classes: free the first time, then paid in coins or with a voucher.
use super::CHOOSE_CLASS;
use crate::bag_screens::item_texts::ItemTexts;
use base_discord::requests::messages::{
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameText, Panel, Rpg, Seat};
use entities_games::rpg_profile::Model as Player;
use guild_adventures::character::classes::choose;
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::fighters::classes::CLASSES;

pub(super) fn row(seat: &Seat<'_>, player: &Player) -> Component {
    let placeholder = if player.class_name.is_none() {
        seat.said("rpg_character_class_placeholder")
    } else if player.reclass_vouchers > 0 {
        let text = "rpg_character_reclass_voucher_placeholder";
        seat.said_number(text, "count", player.reclass_vouchers)
    } else {
        let price = seat.rule("reclassCost");
        seat.said_number("rpg_character_reclass_placeholder", "cost", price)
    };
    let choices = CLASSES.iter().map(|class| Choice {
        label: class.name.to_string(),
        value: class.id.to_string(),
        description: class.passive_description.as_description(),
        emoji: class.emoji.as_emoji(),
        is_chosen: player.class_name.as_deref() == Some(class.id),
    });
    let asked = Asked::one(Rpg::id(seat, CHOOSE_CLASS, &[]), placeholder);
    Component::menu(Menu::of_choices(asked, choices.collect()))
}

/// Changing gives the points of the tree back: unsaid, they would seem lost.
pub(super) async fn chosen(seat: &Seat<'_>, class_id: &str) -> Result<String, Stopped> {
    let chosen = choose(seat, class_id).await?;
    let price = chosen.price.to_string();
    let name = ("name", chosen.class.name);
    let mut told = if chosen.with_voucher {
        seat.said_with("rpg_character_class_changed_voucher", &[name])
    } else if chosen.price > 0 {
        seat.said_with("rpg_character_class_changed", &[name, ("cost", &price)])
    } else {
        seat.said_with("rpg_character_class_chosen", &[name])
    };
    if chosen.points_back > 0 {
        let text = "rpg_character_skill_points_refunded";
        told.push(' ');
        told.push_str(&seat.said_number(text, "points", chosen.points_back));
    }
    Ok(told)
}
