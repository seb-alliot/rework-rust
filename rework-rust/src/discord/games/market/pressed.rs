//! Where each button, menu and form of the market leads.
use super::{
    KEY, Market,
    listing::{AMOUNT, ListingScreen},
    sale::{self, PickScreen, SetupScreen, typed_number},
    stall::StallScreen,
};
use discord_game_screens::{Panel, Piece, Route, Screen, Seat};
use discord_rpg::bag_screens::item_texts::ItemTexts;
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, ComponentCall, FormCall},
    server::servers::runs,
};
use guild_adventures::auction_house::{bid, buy, take_private_news, withdraw};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// These open a form, which only a first answer does; the others are told to Discord before
/// anything is done.
const FORMS: [&str; 2] = ["bidopen", "sellopen"];

/// `/market`.
pub async fn opened(call: &CommandCall) -> Result<(), Failed> {
    let Some(seat) = Seat::of_command(call).await? else {
        return Err(Failed::Undelivered("/market tapé hors d'un serveur"));
    };
    call.answer_later().await?;
    StallScreen::default().show(&seat).await
}

/// The market may have been closed since the message was sent.
async fn is_open(seat: &Seat<'_>) -> Result<bool, Failed> {
    if runs(seat.engine(), seat.guild_id(), KEY).await? {
        return Ok(true);
    }
    seat.refuse(Refusal::of("mkt_disabled", &[]).into()).await?;
    Ok(false)
}

pub async fn pressed(call: &ComponentCall) -> Result<(), Failed> {
    let Some(route) = Market::owned(call, &call.custom_id).await? else {
        return Ok(());
    };
    if !FORMS.contains(&route.action) {
        call.update_later().await?;
    }
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    if !is_open(&seat).await? {
        return Ok(());
    }
    let chosen = call.values.first().map(String::as_str);
    let done = lead(&seat, &route, chosen).await;
    seat.conclude(done).await
}

async fn lead(seat: &Seat<'_>, route: &Route<'_>, chosen: Option<&str>) -> Result<(), Failed> {
    let listing_id = route.part(0).unwrap_or_default();
    // Every button about a listing carries it, then where it was pressed.
    let back = StallScreen::carried_by(route, 1);
    let listing = ListingScreen { listing_id, back };
    match route.action {
        "view" => StallScreen::carried_by(route, 0).show(seat).await,
        "cat" => StallScreen::at(route.part(0), chosen, 0).show(seat).await,
        "open" => listing.show(seat).await,
        "buy" => {
            let done = buy(seat, listing_id).await;
            let done = done.map(|price| seat.said_number("mkt_buy_done", "price", price));
            back.show_done(seat, done).await
        }
        "cancel" => {
            let done = withdraw(seat, listing_id).await;
            let done = done.map(|()| seat.said("mkt_withdraw_done"));
            back.show_done(seat, done).await
        }
        "dm" => {
            let takes = route.part(0) == Some("on");
            let done = take_private_news(seat, takes).await;
            let told = if takes {
                "mkt_dm_turned_on"
            } else {
                "mkt_dm_turned_off"
            };
            let done = done.map(|()| seat.said(told));
            back.show_done(seat, done.map_err(Stopped::from)).await
        }
        "bidopen" => listing.open_bid(seat).await,
        "sellpick" => {
            let page = route.number(0);
            PickScreen { page }.show(seat).await
        }
        "sellsel" => {
            let (item_id, copy_id) = chosen.and_then(|piece| piece.split_once(':')).unzip();
            let piece = Piece::read(item_id, copy_id);
            SetupScreen { piece }.show(seat).await
        }
        // From the sheet of a piece in the bag of `/rpg`.
        "sellsetup" => {
            let piece = Piece::read(route.part(0), route.part(1));
            SetupScreen { piece }.show(seat).await
        }
        "sellopen" => sale::open_form(seat, route).await,
        _ => Ok(()),
    }
}

pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let Some(route) = Market::owned(call, &call.custom_id).await? else {
        return Ok(());
    };
    if call.message.is_some() {
        call.update_later().await?;
    }
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    if !is_open(&seat).await? {
        return Ok(());
    }
    let done = match route.action {
        "sellsubmit" => sale::sent(&seat, call, &route).await,
        "bidsubmit" => {
            let listing_id = route.part(0).unwrap_or_default();
            let back = StallScreen::carried_by(&route, 1);
            let done = offered(&seat, call, listing_id).await;
            let listing = ListingScreen { listing_id, back };
            listing.show_done(&seat, done).await
        }
        _ => Ok(()),
    };
    seat.conclude(done).await
}

async fn offered(seat: &Seat<'_>, form: &FormCall, listing_id: &str) -> Result<String, Stopped> {
    let amount = form.text(AMOUNT).and_then(typed_number);
    let amount = amount.ok_or_else(|| Refusal::of("mkt_invalid_number", &[]))?;
    bid(seat, listing_id, amount).await?;
    Ok(seat.said_with("mkt_bid_done", &[("amount", &amount.to_string())]))
}
