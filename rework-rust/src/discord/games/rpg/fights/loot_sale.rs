//! Selling what a fight left, from under its report.
use runique::prelude::*;
use twilight_model::channel::message::component::Component as Part;

use super::FightTexts;
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_game_screens::{GameIcons, Panel, Route, Rpg, Seat};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::ComponentCall};
use entities_games::{rpg_item::Model as Item, rpg_profile::Model as Player};
use guild_adventures::bag_uses::selling::{Sale, resale_price};
use guild_progression::{
    players::{Playing, bag::Bag},
    refusals::Stopped,
};

/// What `rpg:` calls the button.
pub(super) const SELL: &str = "sellloot";
/// Marks the report of a boss, whose way back is another.
const BOSS: &str = "b";

/// The button that sells the loot, `None` when nothing would come of it. It carries how many
/// they own right after the fight: pressed twice, it never sells one they had before.
pub(super) async fn sale_row(
    seat: &Seat<'_>,
    player: &Player,
    item: &Item,
    is_boss: bool,
) -> Result<Option<Component>, DbErr> {
    let price = resale_price(item);
    if !seat.settings().shop_enabled || price <= 0 {
        return Ok(None);
    }
    let owned = player.held(seat.db(), &item.id).await?.quantity;
    if owned <= 0 {
        return Ok(None);
    }
    let owned = owned.to_string();
    let mut rest = vec![item.id.as_str(), owned.as_str()];
    if is_boss {
        rest.push(BOSS);
    }
    let label = seat.said_with("rpg_fight_sell_loot_btn", &[("price", &price.to_string())]);
    let button = Button::new(Style::Success, Rpg::id(seat, SELL, &rest), label);
    let button = button.with_emoji(&seat.emojis.icon("rpgSell"));
    Ok(Some(Component::buttons(vec![button])))
}

/// Sells the loot and takes the button away, refused or not: pressed again after a sale, it
/// must not stay there doing nothing.
pub(super) async fn sell(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<(), Failed> {
    let sale = Sale {
        item_id: route.part(0).unwrap_or_default(),
        copy_id: None,
        least_owned: route.part(1).and_then(|owned| owned.parse().ok()),
    };
    let sold = sale.conclude(seat).await;
    let title = seat.said("rpg_fight_sell_loot_title");
    let lang = seat.call.lang;
    let told = match sold {
        Ok(sold) => {
            let price = sold.price.to_string();
            let values = [
                ("items", sold.item.name.as_str()),
                ("price", price.as_str()),
                ("emoji", seat.settings().currency_emoji.as_str()),
            ];
            let text = seat.said_with("rpg_fight_sell_loot_done", &values);
            embeds::success(lang, &title, text).await
        }
        Err(why) => {
            if let Stopped::Database(error) = why {
                tracing::error!(%error, guild_id = seat.guild_id(), "butin non revendu");
            }
            embeds::failure(lang, &title, seat.said("rpg_fight_sell_loot_none")).await
        }
    };

    let back = seat.back_row(route.part(2) == Some(BOSS));
    // Bot: rpgPanelService.ts, `handleSellLoot`, replaced all the components of the message,
    // and the report, which is made of them, went away with the button.
    let shown = pressed.message.as_ref();
    match shown.and_then(|shown| with_other_buttons(&shown.components, &back)) {
        Some(parts) => {
            if let Err(error) = pressed.update(Message::components(parts)).await {
                tracing::warn!(%error, "bouton de revente non retiré");
            }
        }
        None => tracing::warn!("compte rendu de combat illisible, bouton de revente gardé"),
    }
    pressed.answer_privately(&Message::embed(told)).await
}

/// The same report, with `row` alone under it instead of its buttons; `None` when it holds
/// something else than what a report is made of.
fn with_other_buttons(parts: &[Part], row: &Component) -> Option<Vec<Component>> {
    let kept = parts
        .iter()
        .filter(|part| !matches!(part, Part::ActionRow(_)));
    let kept = kept.map(|part| {
        Some(match part {
            Part::TextDisplay(text) => Component::text(text.content.clone()),
            Part::Separator(separator) => Component::separator(separator.divider.unwrap_or(true)),
            Part::Container(container) => {
                let mut inside = with_other_buttons(&container.components, row)?;
                inside.push(row.clone());
                Component::container(container.accent_color.flatten(), inside)
            }
            _ => return None,
        })
    });
    kept.collect()
}
