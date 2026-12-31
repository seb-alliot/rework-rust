//! Selling an item by its name (`handleSellSubmit` of `rpgPanelService.ts`).
use base_discord::requests::messages::Embed;
use discord_game_screens::{Panel, Route, Rpg, Seat};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        embeds,
        forms::{Form, TextField},
    },
    sending::calls::FormCall,
};
use entities_games::rpg_item::Model as Item;
use guild_adventures::bag_uses::{contents, selling::Sale};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// What `rpg:nav:` calls the form, which has no screen of its own.
pub(super) const SELL: &str = "sell";
/// The button of the messages sent before the menu.
const OPEN: &str = "sellmodal";
/// The form, once sent.
pub(super) const SOLD: &str = "sellsubmit";
const ITEM: &str = "objet";
const MOST_NAMED: usize = 10;

/// `false` for a button that isn't about selling by name.
pub(super) async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match (route.action, route.part(0)) {
        ("nav", Some(SELL)) | (OPEN, _) => {}
        _ => return Ok(false),
    }
    let title = seat.said("rpg_hub_sell_modal_title");
    let label = seat.said("rpg_hub_sell_field_item");
    let form = Form::new(Rpg::id(seat, SOLD, &[]), title).with(label, TextField::line(ITEM));
    seat.call.open_form(&form).await?;
    Ok(true)
}

/// `false` for another form.
pub(super) async fn sent(
    seat: &Seat<'_>,
    form: &FormCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    if route.action != SOLD {
        return Ok(false);
    }
    match sold(seat, form.text(ITEM).unwrap_or_default()).await {
        Ok(embed) => seat.show(Rpg::alone(seat, embed)).await?,
        Err(why) => seat.refuse(why).await?,
    }
    Ok(true)
}

async fn sold(seat: &Seat<'_>, typed: &str) -> Result<Embed, Stopped> {
    let typed = typed.trim().to_lowercase();
    let player = seat.player().await?;
    let bag = contents(seat.db(), &player).await?;
    let sale = Sale {
        item_id: &named(&bag, &typed)?.id,
        copy_id: None,
        least_owned: None,
    };
    let sold = sale.conclude(seat).await?;

    let price = sold.price.to_string();
    let values = [("item", sold.item.name.as_str()), ("price", price.as_str())];
    let title = seat.said("rpg_sell_success_title");
    let told = seat.said_with("rpg_sell_success_desc", &values);
    let mut embed = embeds::success(seat.call.lang, &title, told).await;
    embed.fields.push((
        seat.said("rpg_sell_new_balance"),
        format!("**{}** {}", sold.balance, seat.settings().currency_emoji),
        false,
    ));
    Ok(embed)
}

/// The item with this very name, else the only one whose name holds it: with several, one
/// sold at random might be the wrong one.
fn named<'a>(bag: &'a [(Item, i32)], typed: &str) -> Result<&'a Item, Refusal> {
    let items = || bag.iter().map(|(item, _)| item);
    if let Some(item) = items().find(|item| item.name.to_lowercase() == typed) {
        return Ok(item);
    }
    let alike: Vec<&Item> = items()
        .filter(|item| item.name.to_lowercase().contains(typed))
        .collect();
    match alike.as_slice() {
        [] => Err(Refusal::of("rpg_sell_not_found_desc", &[("query", typed)])),
        [item] => Ok(item),
        several => {
            let names = several.iter().take(MOST_NAMED);
            let names: Vec<String> = names.map(|item| format!("**{}**", item.name)).collect();
            let names = names.join(", ");
            Err(Refusal::of("rpg_sell_several_match", &[("names", &names)]))
        }
    }
}
