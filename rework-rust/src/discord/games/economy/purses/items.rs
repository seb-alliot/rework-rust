//! `/items`: what a member has in their bag.
use runique::prelude::*;

use super::answers::{Answered, Said};
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::length;
use discord_game_screens::Seat;
use discord_shared::{
    screens::{embeds, panels::PRIMARY},
    sending::calls::CommandCall,
};
use entities_games::{rpg_inventory_item as owned, rpg_item as item};
use guild_progression::{
    players::{
        Playing,
        slots::{Slot, Wears},
    },
    refusals::Stopped,
};

/// A message holds 4000 characters: the rest is for its title and what surrounds the list.
const LONGEST_LIST: usize = 3_500;

pub struct Items;

impl Answered for Items {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_items_error_desc");

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let player = seat.player().await?;
        let bag = owned::Entity::find()
            .find_also_related(item::Entity)
            .filter(owned::Column::RpgProfileId.eq(player.id.as_str()))
            .filter(owned::Column::Quantity.gt(0))
            .order_by_asc(owned::Column::Id)
            .all(seat.db())
            .await?;
        if bag.is_empty() {
            let title = seat.said("b3_items_empty_title");
            let told = seat.said("b3_items_empty_desc");
            let embed = embeds::failure(call.lang, &title, told).await;
            return Ok(Said::ToAll(Message::embed(embed)));
        }
        let lines = bag.iter().filter_map(|(line, item)| {
            let item = item.as_ref()?;
            let worn = match player.slot_of(&item.id).map(Slot::family) {
                Some(Slot::Weapon) => seat.said("b3_items_equipped_weapon"),
                Some(Slot::Armor) => seat.said("b3_items_equipped_armor"),
                Some(_) => seat.said("b3_items_equipped_accessory"),
                None => String::new(),
            };
            let (emoji, name, kind) = (&item.emoji, &item.name, &item.kind);
            let quantity = line.quantity;
            Some(format!("{emoji} **{name}** (x{quantity}) - *{kind}*{worn}"))
        });
        let lines: Vec<String> = lines.collect();
        Ok(Said::ToAll(Message::embed(Embed {
            title: seat.said("b3_items_title"),
            description: Some(seat.said("b3_items_desc")),
            color: PRIMARY,
            fields: vec![(
                seat.said("b3_items_field_content"),
                listed(seat, &lines),
                false,
            )],
            ..Embed::default()
        })))
    }
}

/// The lines that fit, whole, then how many are left out.
fn listed(seat: &Seat<'_>, lines: &[String]) -> String {
    let mut taken = 0;
    let shown = lines
        .iter()
        .take_while(|line| {
            taken += length(line) + 1;
            taken <= LONGEST_LIST
        })
        .count();
    let mut list = lines[..shown].join("\n");
    let hidden = lines.len() - shown;
    if hidden > 0 {
        list.push('\n');
        list.push_str(&seat.said_with("b3_items_more", &[("count", &hidden.to_string())]));
    }
    list
}
