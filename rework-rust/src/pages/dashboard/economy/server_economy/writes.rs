//! What the tabs change, but for the shop: the settings, the items and the players.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{Asked, PATH, items, quick_setup, show};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::economy::{
        BlackMarketRules, CurrencyRules, FreshStart, ItemDetails, ItemGift, PacePick, PlayerFigures,
    },
    guild::economy::{
        difficulty, gambling, item_changes, player_changes, reset, rpg_channels, settings,
        settings_changes,
    },
    pages::dashboard::{
        economy::{
            difficulties::{self, Picked},
            game_items::Items,
            page_writes::{Said, answer_at_once, sent_with, written},
        },
        shared::{
            htmx_forms::{check_action, moved_to},
            member_visit::Visit,
            opened_page::OpenedPage,
            route_answers::{path_of, path_with, query_in, read_answer},
        },
    },
};

const SAVED: &str = "api_ok_update_economy_config";

/// What a change does of what the address opens: an item, a player, an offer.
#[derive(Clone, Copy, PartialEq)]
pub enum Then {
    Stays,
    Closes,
}

/// `POST /economy/settings/save`: one form for three routes. The channels of the game
/// and the gambling games are written only when they change, as the bot's page does:
/// each writes the rules of several commands.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_with::<CurrencyRules>(&request).await {
        Ok(sent) => save_all(&visit, sent).await,
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, saved, Then::Stays).await
}

/// The channels and the games go without a notification, as in the Svelte dashboard.
async fn save_all(visit: &Visit, mut sent: Value) -> Result<Said, Failure> {
    let part = |sent: &mut Value, name: &str| sent.as_object_mut()?.remove(name);
    let channels = part(&mut sent, "channelIds");
    let games = part(&mut sent, "games");
    let said = if are_the_settings(visit, &sent).await {
        Said::default()
    } else {
        change_settings(visit, sent).await?
    };
    if let Some(channels) = channels
        && !are_the_channels(visit, &channels).await
    {
        written(rpg_channels::write(
            visit.engine(),
            visit.member.clone(),
            JsonBody(json!({ "channelIds": channels })),
        ))
        .await?;
    }
    if let Some(games) = games
        && !are_the_games(visit, &games).await
    {
        written(gambling::write(
            visit.engine(),
            visit.member.clone(),
            JsonBody(json!({ "games": games })),
        ))
        .await?;
    }
    Ok(said.on_page("eco_toast_config_saved"))
}

/// Whether the settings already hold what is `sent`.
async fn are_the_settings(visit: &Visit, sent: &Value) -> bool {
    let saved = read_answer::<Value>(settings::read(visit.engine(), visit.member.clone())).await;
    let Some(saved) = saved else {
        return false;
    };
    // A channel that isn't picked comes empty.
    let is_empty = |value: &Value| value.is_null() || value == "";
    let mut sent = sent.as_object().into_iter().flatten();
    sent.all(|(name, value)| {
        let saved = &saved["config"][name];
        saved == value || is_empty(saved) && is_empty(value)
    })
}

/// Whether the game is already played in `sent`, in any order.
async fn are_the_channels(visit: &Visit, sent: &Value) -> bool {
    let sorted = |ids: &Value| {
        let ids = ids.as_array().into_iter().flatten();
        let mut ids: Vec<String> = ids.filter_map(Value::as_str).map(String::from).collect();
        ids.sort();
        ids
    };
    let saved = read_answer::<Value>(rpg_channels::read(visit.engine(), visit.member.clone()));
    let saved = saved.await;
    saved.is_some_and(|saved| sorted(&saved["channelIds"]) == sorted(sent))
}

async fn are_the_games(visit: &Visit, sent: &Value) -> bool {
    let saved = read_answer::<Value>(gambling::read(visit.engine(), visit.member.clone())).await;
    saved.is_some_and(|saved| saved["games"] == *sent)
}

/// `PATCH /economy/config`, whose route holds the rights and the limits.
async fn change_settings(visit: &Visit, sent: Value) -> Result<Said, Failure> {
    let change = settings_changes::change(visit.engine(), visit.member.clone(), JsonBody(sent));
    written(change).await?;
    Ok(Said::of(SAVED))
}

/// `POST /economy/blackmarket/save`
pub async fn save_black_market(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_with::<BlackMarketRules>(&request).await {
        Ok(sent) => change_settings(&visit, sent).await,
        Err(failure) => Err(failure),
    };
    let saved = saved.map(|said| said.on_page("eco_toast_config_saved"));
    answer(&engine, &visit, request, saved, Then::Stays).await
}

/// `POST /economy/module/{state}`: `pause` or `resume`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let is_on = match request.get_path("state") {
        Some("resume") => true,
        Some("pause") => false,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let saved = change_settings(&visit, json!({ "enabled": is_on })).await;
    let saved = saved.map(|said| {
        said.on_page(if is_on {
            "eco_resumed_toast"
        } else {
            "eco_paused_toast"
        })
    });
    answer(&engine, &visit, request, saved, Then::Stays).await
}

/// `POST /economy-setup/save`: the values of the pace picked.
pub async fn save_pace(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = sent_with::<PacePick>(&request).await;
    let saved = match sent.map(|sent| quick_setup::values_of(sent["preset"].as_str())) {
        Ok(Some(values)) => change_settings(&visit, values).await,
        Ok(None) => return Ok(StatusCode::BAD_REQUEST.into_response()),
        Err(failure) => Err(failure),
    };
    let opened = OpenedPage::of(&visit, &request, quick_setup::PATH);
    let (said, failure) = match saved {
        Ok(said) => (said.on_page("eco_toast_config_saved"), None),
        Err(failure) => (Said::default(), Some(failure)),
    };
    if let Some(answer) = answer_at_once(&request, &opened, failure, &said.in_short()).await {
        return Ok(answer);
    }
    let part = quick_setup::show(&engine, &visit, request).await?;
    Ok(said.over(part))
}

/// `POST /economy/reset`: starts a part of the game over.
pub async fn start_over(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done = match sent_with::<FreshStart>(&request).await {
        Ok(sent) => {
            let reset = reset::write(visit.engine(), visit.member.clone(), JsonBody(sent));
            written(reset).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = Said::of("api_ok_reset_economy").on_page("eco_toast_reset_success");
    let done = done.map(|()| said);
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /economy/items/save/{item_id}`, `new` for one more.
pub async fn save_item(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_with::<ItemDetails>(&request).await {
        Ok(sent) => {
            let id = request.get_path("item_id").unwrap_or_default();
            let item = with_the_rest(&visit, id, sent).await;
            let change = item_changes::write(visit.engine(), visit.member.clone(), JsonBody(item));
            written(change).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = Said::of("api_ok_save_rpg_item").on_page("eco_toast_item_saved");
    let saved = saved.map(|()| said);
    answer(&engine, &visit, request, saved, Then::Closes).await
}

/// What was `sent` of the item `id`, with what its form has no reason to show: the
/// route writes zero for what isn't there.
async fn with_the_rest(visit: &Visit, id: &str, sent: Value) -> Value {
    let mut item = Map::new();
    if id != "new" {
        item.insert("id".to_string(), json!(id));
        let items = crate::guild::economy::items::read(visit.engine(), visit.member.clone());
        let known = read_answer::<Items>(items).await;
        let known = known.and_then(|known| known.items.into_iter().find(|item| item.id == id));
        if let Some(Value::Object(kept)) = known.as_ref().map(items::kept) {
            item.extend(kept);
        }
    }
    if let Value::Object(sent) = sent {
        item.extend(sent);
    }
    Value::Object(item)
}

/// `POST /economy/items/{item_id}/delete`
pub async fn delete_item(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("item_id").unwrap_or_default();
    let item = path_with("item_id", id)?;
    let removal = item_changes::remove(visit.engine(), visit.member.clone(), item);
    let said = Said::of("api_ok_delete_rpg_item").on_page("eco_toast_item_deleted");
    let done = written(removal).await.map(|_| said);
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /economy/items/difficulty`: says first what it changes.
pub async fn change_prices(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let picked = difficulties::pick(&request, &items::DIFFICULTY, json!({}), |body| {
        difficulty::of_prices(visit.engine(), visit.member.clone(), JsonBody(body))
    });
    let done = match picked.await {
        Ok(Picked::Asks(question)) => return Ok(question),
        Ok(Picked::Done(said)) => Ok(said),
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /economy/players/{user_id}/save`
pub async fn save_player(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let player = path_with("user_id", request.get_path("user_id").unwrap_or_default())?;
    let saved = match sent_with::<PlayerFigures>(&request).await {
        Ok(sent) => {
            let engine = visit.engine();
            let change =
                player_changes::change(engine, visit.member.clone(), player, JsonBody(sent));
            written(change).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = Said::of("api_ok_update_rpg_player").on_page("eco_toast_player_saved");
    let saved = saved.map(|()| said);
    answer(&engine, &visit, request, saved, Then::Closes).await
}

/// `POST /economy/players/{user_id}/items`: an item for the bag that is open.
pub async fn give_item(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let player = path_with("user_id", request.get_path("user_id").unwrap_or_default())?;
    let done = match sent_with::<ItemGift>(&request).await {
        Ok(sent) => {
            let engine = visit.engine();
            let gift = player_changes::give(engine, visit.member.clone(), player, JsonBody(sent));
            written(gift).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let done = done.map(|()| Said::of("api_ok_grant_rpg_item"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /economy/players/{user_id}/items/{item_id}/take/{quantity}`
pub async fn take_item(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let named = |name: &str| request.get_path(name).unwrap_or_default();
    let item = path_of(json!({ "user_id": named("user_id"), "item_id": named("item_id") }))?;
    let quantity = urlencoding::encode(named("quantity")).into_owned();
    let quantity = query_in(&format!("/?quantity={quantity}"))?;
    let removal = player_changes::take(visit.engine(), visit.member.clone(), item, quantity);
    let done = written(removal).await;
    let done = done.map(|_| Said::of("api_ok_remove_rpg_item"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// The tab the change was sent from, which says what is `done`; or why it was refused.
pub async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Said, Failure>,
    then: Then,
) -> Result<Response, Failure> {
    let mut opened = OpenedPage::of(visit, &request, PATH);
    let is_closed = done.is_ok() && then == Then::Closes;
    let mut asked: Asked = opened.asked();
    if is_closed {
        asked = asked.closed();
        opened = opened.asking(&asked.search());
    }
    let (said, failure) = match done {
        Ok(said) => (said, None),
        Err(failure) => (Said::default(), Some(failure)),
    };
    if let Some(answer) = answer_at_once(&request, &opened, failure, &said.in_short()).await {
        return Ok(answer);
    }
    let address = opened.address();
    let part = show(engine, visit, request, &opened.tab, asked).await?;
    let part = said.over(part);
    Ok(if is_closed {
        moved_to(part, &address)
    } else {
        part
    })
}
