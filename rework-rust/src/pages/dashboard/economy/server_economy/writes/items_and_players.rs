//! The items, and what the players own.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{Then, answer};
use crate::items;
use base::common::web::{request::JsonBody, response::Failure};
use guild_economy::{
    formulaires::{GivenItem, Item, PlayerStatistics},
    game_settings::difficulty,
    objects::item_changes,
    people::player_changes,
};
use page_difficulties::{self as difficulties, Picked};
use pages_core::dashboard::{
    economy::{
        game_items::Items,
        page_writes::{Said, answer_of_write, sent_form_values},
    },
    shared::{
        answers::route_answers::{path_of, path_with, query_in, read_answer},
        forms::htmx_forms::check_action,
        page::member_visit::Visit,
    },
};

/// `POST /economy/items/save/{item_id}`, `new` for one more.
pub async fn save_item(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<Item>(&request).await {
        Ok(sent) => {
            let id = request.get_path("item_id").unwrap_or_default();
            let item = with_missing_fields(&visit, id, sent).await;
            let change =
                item_changes::save_item(visit.engine(), visit.member.clone(), JsonBody(item));
            answer_of_write(change).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = Said::of("api_ok_save_rpg_item").on_page("eco_toast_item_saved");
    let saved = saved.map(|()| said);
    answer(&engine, &visit, request, saved, Then::Closes).await
}

/// What was `sent` of the item `id`, with what its form has no reason to show: the
/// route writes zero for what isn't there.
async fn with_missing_fields(visit: &Visit, id: &str, sent: Value) -> Value {
    let mut item = Map::new();
    if id != "new" {
        item.insert("id".to_string(), json!(id));
        let items = guild_economy::objects::items::read(visit.engine(), visit.member.clone());
        let known = read_answer::<Items>(items).await;
        let known = known.and_then(|known| known.items.into_iter().find(|item| item.id == id));
        if let Some(Value::Object(kept)) = known.as_ref().map(items::item_without_zeros) {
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
    let done = answer_of_write(removal).await.map(|_| said);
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
    let saved = match sent_form_values::<PlayerStatistics>(&request).await {
        Ok(sent) => {
            let engine = visit.engine();
            let change =
                player_changes::change(engine, visit.member.clone(), player, JsonBody(sent));
            answer_of_write(change).await.map(drop)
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
    let done = match sent_form_values::<GivenItem>(&request).await {
        Ok(sent) => {
            let engine = visit.engine();
            let gift = player_changes::give(engine, visit.member.clone(), player, JsonBody(sent));
            answer_of_write(gift).await.map(drop)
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
    let done = answer_of_write(removal).await;
    let done = done.map(|_| Said::of("api_ok_remove_rpg_item"));
    answer(&engine, &visit, request, done, Then::Stays).await
}
