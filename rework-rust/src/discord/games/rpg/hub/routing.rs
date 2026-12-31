//! `/rpg`, and where each of its buttons, menus and forms goes (`handleRpgButton` and the
//! others of `rpgPanelService.ts`).
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, ComponentCall, FormCall},
};
use guild_economy::shipped_content;
use guild_progression::{players::Playing, refusals::Stopped};

use super::{
    HubScreen, OtherCharacter,
    menu::{MENU, TOWER},
    payment::{self, PAID},
    sale::{self, SELL, SOLD},
};
use crate::{
    arena, bag_screens, bestiary, catalog, character, dungeons, fights, fishing, goals, guilds,
    journeys, shops,
    staff::{self, ADMIN},
    workshop,
};
use discord_game_screens::{Panel, Route, Rpg, Screen, Seat, potions::DRINK};
use discord_tower::{home::HomeScreen as TowerHome, raids::attack};

/// Told to Discord before anything is done: it only waits three seconds, and a purchase
/// made too late would look refused.
///
/// The others can't be. `sellmodal`, `payto`, `guildcreateopen`, `guildjoinopen`,
/// `guilddepositopen`, `guildeditopen`, `adminsetopen` and `admindropopen` open a form, which
/// only a first answer does; the fights turn by turn and `raidattack` do it themselves; what
/// the staff does is answered at once.
#[rustfmt::skip]
const LONG: &[&str] = &[
    payment::OPEN, DRINK,
    "invopen", "invtoggle", "invtoggleselect", "invcat", "invuse2", "invsell", "invsalvage", "invfav",
    "shopbuy", "shopopen", "shopitem", "shopcat", "bmbuy",
    "itemopen", "itembookcat", "itembooksrc",
    "bestopen", "bestfilter", "track", "untrack",
    "fight", "hunt", "bossfight", "bossselect", "sellloot", "arenafight",
    "daily", "work", "fish", "dest", "choice", "dgenter", "dgfight", "dgleave",
    "allocstat", "classselect", "skillbuy", "skillrespec", "titleselect",
    "craft", "upgrade", "enchantpick", "enchantapply", "enchantremove",
    "guildjoinid", "guildleaveask", "guildleaveyes", "guildleaveno", "guildview",
    "villagebuild", "warscope",
    PAID, SOLD, "guildcreatesubmit", "guildjoinsubmit", "guilddepositsubmit", "guildeditsubmit",
];

/// `/rpg`: one's own character, or that of the member named.
pub async fn opened(call: &CommandCall) -> Result<(), Failed> {
    let Some(seat) = Seat::of_command(call).await? else {
        return Err(Failed::Undelivered("/rpg tapé hors d'un serveur"));
    };
    if !seat.settings().enabled {
        let why = seat.said("rpg_module_disabled_desc");
        return seat.tell_failure("rpg_module_disabled_title", why).await;
    }
    call.answer_later().await?;
    shipped_content::write_missing(seat.db()).await?;
    let other = call.member("membre").map(|chosen| chosen.user);
    let drawn = match other.filter(|user| user.id != call.user.id) {
        Some(user) => OtherCharacter(user).draw(&seat).await,
        None => HubScreen.draw(&seat).await,
    };
    match drawn {
        Ok(view) => seat.show(view).await,
        Err(Stopped::Database(error)) => Err(error.into()),
        Err(why) => seat.refuse(why).await,
    }
}

/// Every button and every menu named `rpg:`.
pub async fn pressed(call: &ComponentCall) -> Result<(), Failed> {
    let Some(route) = Rpg::owned(call, &call.custom_id).await? else {
        return Ok(());
    };
    // A choice of the menu leads where a button would.
    let chosen;
    let route = if route.action == MENU {
        let to = call.values.first().map_or("", String::as_str);
        chosen = format!("{}:nav:{}:{to}", Rpg::PREFIX, route.owner_id);
        match Rpg::route(&chosen) {
            Some(route) => route,
            None => return Ok(()),
        }
    } else {
        route
    };
    let is_long = match route.action {
        "nav" => !matches!(route.part(0), Some(ADMIN | SELL)),
        action => LONG.contains(&action),
    };
    if is_long {
        call.update_later().await?;
    }
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let done = lead(&seat, call, &route).await;
    seat.conclude(done).await
}

async fn lead(seat: &Seat<'_>, call: &ComponentCall, route: &Route<'_>) -> Result<(), Failed> {
    if route.action == "noop" {
        return Ok(());
    }
    shipped_content::write_missing(seat.db()).await?;
    // `more` was a screen of its own, and the auction house a choice of the menu: the
    // messages already sent still name them.
    match (route.action, route.part(0)) {
        ("nav", Some("hub" | "more" | "market")) => return HubScreen.show(seat).await,
        ("nav", Some(TOWER)) => return TowerHome.show(seat).await,
        _ => {}
    }
    // Each says whether the button was its own; the first one ends it.
    let _is_known = fights::pressed(seat, call, route).await?
        || bag_screens::pressed(seat, call, route).await?
        || shops::pressed(seat, call, route).await?
        || goals::pressed(seat, route).await?
        || journeys::pressed(seat, route).await?
        || fishing::pressed(seat, route).await?
        || dungeons::pressed(seat, route).await?
        || character::pressed(seat, call, route).await?
        || workshop::pressed(seat, call, route).await?
        || bestiary::pressed(seat, call, route).await?
        || catalog::pressed(seat, call, route).await?
        || guilds::pressed(seat, call, route).await?
        || arena::pressed(seat, call, route).await?
        || attack::pressed(seat, route).await?
        || payment::pressed(seat, call, route).await?
        || sale::pressed(seat, route).await?
        || staff::pressed(seat, call, route).await?;
    Ok(())
}

/// Every form named `rpg:`.
pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let Some(route) = Rpg::owned(call, &call.custom_id).await? else {
        return Ok(());
    };
    let is_long = LONG.contains(&route.action);
    if is_long && call.message.is_some() {
        call.update_later().await?;
    }
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let done = receive(&seat, call, &route).await;
    seat.conclude(done).await
}

async fn receive(seat: &Seat<'_>, form: &FormCall, route: &Route<'_>) -> Result<(), Failed> {
    let _is_known = guilds::sent(seat, form, route).await?
        || payment::sent(seat, form, route).await?
        || sale::sent(seat, form, route).await?
        || staff::sent(seat, form, route).await?;
    Ok(())
}
