//! The objects and the settings of the game, saved.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, tower_floors::save_floors};
use crate::tower as tower_tab;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{Said, answer_of_write, sent_form_values},
    visit::member_visit::Visit,
};
use form_shared::page_form::PageForm;
use guild_economy::{
    adventure::{adventure_changes, dungeon_changes},
    creatures::monster_changes,
    fishing::fish_changes,
    formulaires::{
        AdventureEvent, Dungeon, FLOORS, Fish, GameSettings, Monster, RaidBoss, Recipe, Title,
        TowerReward, TowerSettings,
        general::role_playing::{GameQuestDetails, KEPT},
    },
    game_settings::settings_changes,
    objects::recipe_changes,
    people::title_changes,
    raids::raid_boss_changes,
    rewards::quests,
    tower,
};
use tools::writing::translated_texts::text;

/// `None` for what the game doesn't have.
pub(super) async fn save_one(visit: &Visit, request: &Page, what: &str) -> Option<Done> {
    Some(match what {
        "recipes" | "monsters" | "dungeons" | "fish" => {
            save_game_object(visit, request, what).await
        }
        "quests" | "titles" | "events" | "bosses" => {
            save_other_game_object(visit, request, what).await
        }
        "raid" | "clan-bridge" | "rules" => save_settings(visit, request).await,
        "tower-settings" => save_towers(visit, request).await,
        "tower-floors" => save_floors(visit, request, false).await,
        "clan-tower-floors" => save_floors(visit, request, true).await,
        "tower-rewards" => save_tower_reward(visit, request).await,
        _ => return None,
    })
}

async fn save_game_object(visit: &Visit, request: &Page, what: &str) -> Done {
    let (engine, member) = (visit.engine(), visit.member.clone());
    Ok(match what {
        "recipes" => {
            let body = form_over_known_values::<Recipe>(request).await?;
            answer_of_write(recipe_changes::save_recipe(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_recipe").on_page("eco_recipe_saved")
        }
        "monsters" => {
            let body = form_over_known_values::<Monster>(request).await?;
            answer_of_write(monster_changes::save_monster(
                engine,
                member,
                JsonBody(body),
            ))
            .await?;
            Said::of("api_ok_save_rpg_monster").on_page("eco_toast_monster_saved")
        }
        "dungeons" => {
            let mut body = form_over_known_values::<Dungeon>(request).await?;
            let floors = body.as_object_mut().and_then(|body| body.remove(FLOORS));
            body["bossNames"] = match floors {
                Some(Value::Array(floors)) => floors.into_iter().map(boss_name).collect(),
                _ => Value::Array(Vec::new()),
            };
            // The bot answers as long as the server has none of the shipped creatures.
            let sent = visit.request_with(Method::POST, "/economy/dungeons", &body);
            answer_of_write(dungeon_changes::save_dungeon(engine, member, sent)).await?;
            Said::of("api_ok_save_rpg_dungeon")
        }
        _ => {
            let body = form_over_known_values::<Fish>(request).await?;
            answer_of_write(fish_changes::save_fish(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_fish")
        }
    })
}

fn boss_name(mut floor: Value) -> Value {
    let name = floor.get_mut("bossName").map(Value::take);
    name.unwrap_or_default()
}

async fn save_other_game_object(visit: &Visit, request: &Page, what: &str) -> Done {
    let (engine, member) = (visit.engine(), visit.member.clone());
    Ok(match what {
        "quests" => {
            let body = form_over_known_values::<GameQuestDetails>(request).await?;
            answer_of_write(quests::save_quest(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_quest").on_page("eco_quest_toast_saved")
        }
        "titles" => {
            let body = form_over_known_values::<Title>(request).await?;
            answer_of_write(title_changes::save_title(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_title")
        }
        "events" => {
            let body = form_over_known_values::<AdventureEvent>(request).await?;
            answer_of_write(adventure_changes::save_adventure_event(
                engine,
                member,
                JsonBody(body),
            ))
            .await?;
            Said::of("api_ok_save_rpg_event")
        }
        _ => {
            let body = form_over_known_values::<RaidBoss>(request).await?;
            answer_of_write(raid_boss_changes::save_boss(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_raid_boss").on_page("eco_raid_toast_boss_saved")
        }
    })
}

/// What the form `F` sent, over what the page knew of the thing.
async fn form_over_known_values<F: PageForm>(request: &Page) -> Result<Value, Failure> {
    let mut sent = sent_form_values::<F>(request).await?;
    let kept = sent.as_object_mut().and_then(|sent| sent.remove(KEPT));
    let mut whole = kept.filter(Value::is_object).unwrap_or_else(|| json!({}));
    merge_over(&mut whole, sent);
    Ok(whole)
}

/// Puts `sent` over `known`, one field at a time; a list is replaced.
fn merge_over(known: &mut Value, sent: Value) {
    match (known, sent) {
        (Value::Object(known), Value::Object(sent)) => {
            for (name, value) in sent {
                merge_over(known.entry(name).or_insert(Value::Null), value);
            }
        }
        (known, sent) => *known = sent,
    }
}

/// Some of the settings of the economy, written on the tab they are about.
async fn save_settings(visit: &Visit, request: &Page) -> Done {
    let sent = sent_form_values::<GameSettings>(request).await?;
    Ok(change_settings(visit, sent)
        .await?
        .on_page("eco_toast_config_saved"))
}

/// `PATCH /economy/config`
pub(super) async fn change_settings(visit: &Visit, sent: Value) -> Done {
    let change = settings_changes::change(visit.engine(), visit.member.clone(), JsonBody(sent));
    answer_of_write(change).await?;
    Ok(Said::of("api_ok_update_economy_config"))
}

/// Both towers are written from the same bar: each only when it was changed.
async fn save_towers(visit: &Visit, request: &Page) -> Done {
    let mut sent = sent_form_values::<TowerSettings>(request).await?;
    let clan = sent.as_object_mut().and_then(|sent| sent.remove("clan"));
    let mut said = Vec::new();
    if sent.as_object().is_some_and(|sent| !sent.is_empty()) {
        change_tower(visit, sent).await?;
        said.push("api_ok_save_rpg_tower");
    }
    if let Some(clan) = clan {
        change_clan_tower(visit, clan).await?;
        said.push("api_ok_save_rpg_clan_tower");
    }
    Ok(Said::all(&said))
}

/// The route takes the settings whole: what isn't sent goes back to its usual value.
async fn change_tower(visit: &Visit, sent: Value) -> Result<(), Failure> {
    let saved = tower_tab::saved_settings(visit).await;
    let mut settings =
        saved.ok_or_else(|| Failure::refused(StatusCode::BAD_GATEWAY, &text("save_failed")))?;
    merge_over(&mut settings, sent);
    let body = JsonBody(settings);
    let write = tower::settings_changes::save_settings(visit.engine(), visit.member.clone(), body);
    answer_of_write(write).await.map(drop)
}

async fn save_tower_reward(visit: &Visit, request: &Page) -> Done {
    let body = JsonBody(form_over_known_values::<TowerReward>(request).await?);
    let change = tower::reward_changes::save_reward(visit.engine(), visit.member.clone(), body);
    answer_of_write(change).await?;
    Ok(Said::of("api_ok_save_rpg_tower_reward"))
}

/// The words of `list` as numbers, `null` for what isn't one.
fn numbers_in(list: &Value) -> Value {
    let words = list.as_array().into_iter().flatten();
    words
        .map(|word| Value::from(word.as_str().and_then(|word| word.parse::<i64>().ok())))
        .collect()
}

async fn change_clan_tower(visit: &Visit, mut sent: Value) -> Result<(), Failure> {
    for name in ["podiumPoints", "milestones"] {
        if let Some(list) = sent.get_mut(name) {
            *list = numbers_in(list);
        }
    }
    let body = JsonBody(sent);
    let change = tower::clan_changes::save_clan_tower(visit.engine(), visit.member.clone(), body);
    answer_of_write(change).await.map(drop)
}
