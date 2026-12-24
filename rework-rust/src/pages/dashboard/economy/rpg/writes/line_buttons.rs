//! The buttons of the lines: turned on, turned off, deleted.
use std::pin::Pin;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use super::{Done, Then, answer, named, saving::change_settings};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::InGuild;
use guild_economy::{
    adventure::{adventure_changes, dungeon_changes, dungeon_first_clear},
    creatures::monster_changes,
    fishing::{fish_book_rewards, fish_changes},
    objects::recipe_changes,
    people::{guild_changes, title_changes},
    raids::raid_boss_changes,
    rewards::quests,
    tower,
};
use pages_core::dashboard::{
    economy::page_writes::{Said, answer_of_write, ask_bot_to_change},
    shared::{
        answers::route_answers::path_with, forms::htmx_forms::check_action,
        page::member_visit::Visit, writing::translated_texts::text,
    },
};

/// `POST /rpg/{what}/{id}/{deed}`: the buttons without a field.
pub async fn run_line_button(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let [what, id, deed] = ["what", "id", "deed"].map(|name| named(&request, name));
    let done = match deed {
        "delete" | "dissolve" => delete(&visit, what, id).await,
        "on" | "off" => switch_game_object(&visit, what, id, deed).await,
        _ => act_once(&visit, what, id, deed).await,
    };
    let then = if matches!(deed, "delete" | "dissolve") {
        Then::Closes
    } else {
        Then::Stays
    };
    let Some(done) = done else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    answer(&engine, &visit, request, done, then).await
}

/// What `route`, one of our routes, does to the object `id` its address calls
/// `name`.
///
/// Each call is put on the heap by a function of its own: side by side in the
/// one that picks them, clippy counted half a megabyte of stack for them.
fn written_to<'a, T, F>(
    visit: &Visit,
    name: &str,
    id: &str,
    route: impl FnOnce(Extension<AEngine>, InGuild, Path<T>) -> F,
) -> Pin<Box<dyn Future<Output = Result<Value, Failure>> + Send + 'a>>
where
    T: DeserializeOwned,
    F: Future<Output = Result<Response, Failure>> + Send + 'a,
{
    let written = path_with(name, id)
        .map(|object| answer_of_write(route(visit.engine(), visit.member.clone(), object)));
    Box::pin(async move { written?.await })
}

/// `None` for what the game doesn't have.
async fn delete(visit: &Visit, what: &str, id: &str) -> Option<Done> {
    let done = async {
        Ok::<_, Failure>(Some(match what {
            "recipes" => {
                written_to(visit, "recipe_id", id, recipe_changes::remove).await?;
                Said::of("api_ok_delete_rpg_recipe").on_page("eco_recipe_deleted")
            }
            "monsters" => {
                written_to(visit, "monster_id", id, monster_changes::remove).await?;
                Said::of("api_ok_delete_rpg_monster").on_page("eco_toast_monster_deleted")
            }
            "dungeons" => {
                let path = format!("/economy/dungeons/{}", urlencoding::encode(id));
                let sent = visit.request_with(Method::DELETE, &path, &json!({}));
                written_to(visit, "dungeon_id", id, |engine, member, dungeon| {
                    dungeon_changes::remove(engine, member, dungeon, sent)
                })
                .await?;
                Said::of("api_ok_delete_rpg_dungeon")
            }
            "fish" => {
                written_to(visit, "key", id, fish_changes::remove).await?;
                Said::of("api_ok_delete_rpg_fish")
            }
            "events" => {
                written_to(visit, "event_id", id, adventure_changes::remove).await?;
                Said::of("api_ok_delete_rpg_event")
            }
            "quests" => {
                written_to(visit, "quest_id", id, quests::remove).await?;
                Said::of("api_ok_delete_rpg_quest").on_page("eco_quest_toast_deleted")
            }
            "titles" => {
                written_to(visit, "title_id", id, title_changes::remove).await?;
                Said::of("api_ok_delete_rpg_title")
            }
            "bosses" => {
                written_to(visit, "boss_id", id, raid_boss_changes::remove).await?;
                Said::of("api_ok_delete_rpg_raid_boss").on_page("eco_raid_toast_boss_deleted")
            }
            "guilds" => {
                written_to(visit, "rpg_guild_id", id, guild_changes::dissolve).await?;
                Said::of("api_ok_dissolve_rpg_guild")
            }
            "tower-rewards" => {
                written_to(visit, "reward_id", id, tower::reward_changes::remove).await?;
                Said::of("api_ok_delete_rpg_tower_reward")
            }
            _ => return Ok(None),
        }))
    };
    done.await.transpose()
}

/// `None` for what isn't turned on and off.
async fn switch_game_object(visit: &Visit, what: &str, id: &str, deed: &str) -> Option<Done> {
    let is_on = deed == "on";
    let state = json!({ "enabled": is_on });
    let done = async {
        Ok::<_, Failure>(Some(match (what, id) {
            ("monsters", _) => {
                written_to(visit, "monster_id", id, |engine, member, monster| {
                    monster_changes::switch(engine, member, monster, JsonBody(state))
                })
                .await?;
                Said::of("api_ok_set_rpg_monster_enabled").on_page(if is_on {
                    "eco_toast_monster_enabled"
                } else {
                    "eco_toast_monster_disabled"
                })
            }
            ("dungeons", _) => {
                written_to(visit, "dungeon_id", id, |engine, member, dungeon| {
                    dungeon_changes::switch(engine, member, dungeon, JsonBody(state))
                })
                .await?;
                Said::of("api_ok_set_rpg_dungeon_enabled")
            }
            ("fish", _) => {
                written_to(visit, "key", id, |engine, member, fish| {
                    fish_changes::switch(engine, member, fish, JsonBody(state))
                })
                .await?;
                Said::of("api_ok_set_rpg_fish_enabled")
            }
            ("events", _) => {
                written_to(visit, "event_id", id, |engine, member, event| {
                    adventure_changes::switch(engine, member, event, JsonBody(state))
                })
                .await?;
                Said::of("api_ok_set_rpg_event_enabled")
            }
            ("settings", "game") if is_on => change_settings(visit, state)
                .await?
                .on_page("eco_resumed_toast"),
            _ => return Ok(None),
        }))
    };
    done.await.transpose()
}

async fn act_once(visit: &Visit, what: &str, id: &str, deed: &str) -> Option<Done> {
    let done = async {
        let (engine, member) = (visit.engine(), visit.member.clone());
        Ok::<_, Failure>(Some(match (what, id, deed) {
            ("dungeons", _, "forget-first") => {
                written_to(visit, "dungeon_id", id, dungeon_first_clear::forget).await?;
                Said::of("api_ok_reset_rpg_dungeon_first_clear")
            }
            ("fish-rewards", _, "reset") => {
                written_to(visit, "tier", id, fish_book_rewards::reset).await?;
                Said::of("api_ok_reset_rpg_fishbook_reward")
            }
            // One of the bot, changed by the server: it goes back to what it was.
            ("monsters", _, "restore") => {
                written_to(visit, "monster_id", id, monster_changes::remove).await?;
                Said::of("api_ok_delete_rpg_monster").on_page("eco_toast_monster_restored")
            }
            ("raid", "bosses", "restore") => {
                let restored = answer_of_write(raid_boss_changes::restore(engine, member)).await?;
                let said = Said::of("api_ok_restore_rpg_raid_bosses");
                let said = said.on_page("eco_raid_toast_restored");
                if restored["restored"] == json!(0) {
                    said.and_for_information(text("eco_raid_restore_none"))
                } else {
                    said
                }
            }
            // The bot announces it and keeps its clock.
            ("raid", "week", "start") => {
                ask_bot_to_change(visit, Method::POST, "/economy/raid/start", &json!({})).await?;
                Said::of("api_ok_start_rpg_raid").on_page("eco_raid_toast_started")
            }
            ("tower", "players" | "everything", "reset") => {
                let body = JsonBody(json!({ "everything": id == "everything" }));
                answer_of_write(tower::restarts::reset(engine, member, body)).await?;
                Said::of("api_ok_reset_rpg_tower")
            }
            _ => return Ok(None),
        }))
    };
    done.await.transpose()
}
