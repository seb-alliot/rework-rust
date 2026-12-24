//! What the tabs of the game change. Their routes hold the rights, the limits and
//! the refusals.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, bestiary, show, tower as tower_tab};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::{
        economy::role_playing::{
            AdventureDetails, BestiaryFile, BookRewardDetails, ClanBridge, CreatureDetails,
            DungeonDetails, FLOORS, FishDetails, GameQuestDetails, KEPT, PlayerGuildDetails,
            RaidBossDetails, RaidRules, RecipeDetails, TitleDetails, TitleGift, TowerRewardDetails,
            TowerSeason, TowerSettings,
        },
        shared::page_form::PageForm,
    },
    guild::economy::{
        adventure_changes, bestiary_import, difficulty, dungeon_changes, dungeon_first_clear,
        fish_book_rewards, fish_changes, guild_changes, monster_changes, quests, raid_boss_changes,
        recipe_changes, settings_changes, title_changes, tower,
    },
    pages::dashboard::{
        economy::{
            difficulties::{self, Picked},
            page_writes::{Said, answer_at_once, done_by_bot, sent_with, written},
        },
        shared::{
            htmx_forms::{check_action, moved_to},
            member_visit::Visit,
            opened_page::OpenedPage,
            route_answers::{path_of, path_with},
            translated_texts::{text, text_with},
        },
    },
};

/// What a change does of the form the address opens.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Stays,
    Closes,
}

type Done = Result<Said, Failure>;

/// `POST /rpg/{what}/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let what = request.get_path("what").unwrap_or_default();
    // Its settings are beside the form of a boss, which may be open.
    let then = if what == "raid" {
        Then::Stays
    } else {
        Then::Closes
    };
    let Some(done) = save_one(&visit, &request, what).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    answer(&engine, &visit, request, done, then).await
}

/// `None` for what the game doesn't have.
async fn save_one(visit: &Visit, request: &Page, what: &str) -> Option<Done> {
    Some(match what {
        "recipes" | "monsters" | "dungeons" | "fish" => save_thing(visit, request, what).await,
        "quests" | "titles" | "events" | "bosses" => save_other_thing(visit, request, what).await,
        "raid" => save_settings::<RaidRules>(visit, request).await,
        "clan-bridge" => save_settings::<ClanBridge>(visit, request).await,
        "tower-settings" => save_towers(visit, request).await,
        "tower-rewards" => save_tower_reward(visit, request).await,
        _ => return None,
    })
}

async fn save_thing(visit: &Visit, request: &Page, what: &str) -> Done {
    let (engine, member) = (visit.engine(), visit.member.clone());
    Ok(match what {
        "recipes" => {
            let body = whole::<RecipeDetails>(request).await?;
            written(recipe_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_recipe").on_page("eco_recipe_saved")
        }
        "monsters" => {
            let body = whole::<CreatureDetails>(request).await?;
            written(monster_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_monster").on_page("eco_toast_monster_saved")
        }
        "dungeons" => {
            let mut body = whole::<DungeonDetails>(request).await?;
            let floors = body.as_object_mut().and_then(|body| body.remove(FLOORS));
            let bosses = floors.as_ref().and_then(Value::as_array).into_iter();
            let bosses = bosses.flatten().map(|floor| floor["bossName"].clone());
            body["bossNames"] = bosses.collect();
            // The bot answers as long as the server has none of the shipped creatures.
            let sent = visit.request_with(Method::POST, "/economy/dungeons", &body);
            written(dungeon_changes::write(engine, member, sent)).await?;
            Said::of("api_ok_save_rpg_dungeon")
        }
        _ => {
            let body = whole::<FishDetails>(request).await?;
            written(fish_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_fish")
        }
    })
}

async fn save_other_thing(visit: &Visit, request: &Page, what: &str) -> Done {
    let (engine, member) = (visit.engine(), visit.member.clone());
    Ok(match what {
        "quests" => {
            let body = whole::<GameQuestDetails>(request).await?;
            written(quests::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_quest").on_page("eco_quest_toast_saved")
        }
        "titles" => {
            let body = whole::<TitleDetails>(request).await?;
            written(title_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_title")
        }
        "events" => {
            let body = whole::<AdventureDetails>(request).await?;
            written(adventure_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_event")
        }
        _ => {
            let body = whole::<RaidBossDetails>(request).await?;
            written(raid_boss_changes::write(engine, member, JsonBody(body))).await?;
            Said::of("api_ok_save_rpg_raid_boss").on_page("eco_raid_toast_boss_saved")
        }
    })
}

/// What the form `F` sent, over what the page knew of the thing.
async fn whole<F: PageForm>(request: &Page) -> Result<Value, Failure> {
    let mut sent = sent_with::<F>(request).await?;
    let kept = sent.as_object_mut().and_then(|sent| sent.remove(KEPT));
    let mut whole = kept.filter(Value::is_object).unwrap_or_else(|| json!({}));
    put_over(&mut whole, sent);
    Ok(whole)
}

/// Puts `sent` over `known`, one field at a time; a list is replaced.
fn put_over(known: &mut Value, sent: Value) {
    match (known, sent) {
        (Value::Object(known), Value::Object(sent)) => {
            for (name, value) in sent {
                put_over(known.entry(name).or_insert(Value::Null), value);
            }
        }
        (known, sent) => *known = sent,
    }
}

/// Some of the settings of the economy, written on the tab they are about.
async fn save_settings<F: PageForm>(visit: &Visit, request: &Page) -> Done {
    let sent = sent_with::<F>(request).await?;
    Ok(change_settings(visit, sent)
        .await?
        .on_page("eco_toast_config_saved"))
}

/// `PATCH /economy/config`
async fn change_settings(visit: &Visit, sent: Value) -> Done {
    let change = settings_changes::change(visit.engine(), visit.member.clone(), JsonBody(sent));
    written(change).await?;
    Ok(Said::of("api_ok_update_economy_config"))
}

/// Both towers are written from the same bar: each only when it was changed.
async fn save_towers(visit: &Visit, request: &Page) -> Done {
    let mut sent = sent_with::<TowerSettings>(request).await?;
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
    put_over(&mut settings, sent);
    let body = JsonBody(settings);
    let write = tower::settings_changes::write(visit.engine(), visit.member.clone(), body);
    written(write).await.map(drop)
}

async fn save_tower_reward(visit: &Visit, request: &Page) -> Done {
    let body = JsonBody(whole::<TowerRewardDetails>(request).await?);
    let change = tower::reward_changes::write(visit.engine(), visit.member.clone(), body);
    written(change).await?;
    Ok(Said::of("api_ok_save_rpg_tower_reward"))
}

/// The words of `list` as numbers, `null` for what isn't one.
fn numbers_in(list: &Value) -> Value {
    let words = list.as_array().into_iter().flatten();
    words
        .map(|word| json!(word.as_str().and_then(|word| word.parse::<i64>().ok())))
        .collect()
}

async fn change_clan_tower(visit: &Visit, mut sent: Value) -> Result<(), Failure> {
    for name in ["podiumPoints", "milestones"] {
        if let Some(list) = sent.get_mut(name) {
            *list = numbers_in(list);
        }
    }
    let body = JsonBody(sent);
    let change = tower::clan_changes::write(visit.engine(), visit.member.clone(), body);
    written(change).await.map(drop)
}

/// `POST /rpg/guilds/{id}/save`
pub async fn save_guild(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let guild = path_with("rpg_guild_id", named(&request, "id"))?;
    let done = async {
        let sent = JsonBody(sent_with::<PlayerGuildDetails>(&request).await?);
        let change = guild_changes::change(visit.engine(), visit.member.clone(), guild, sent);
        written(change).await?;
        Ok(Said::of("api_ok_update_rpg_guild"))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Closes).await
}

/// `POST /rpg/guilds/{id}/members/{user_id}/remove`
pub async fn remove_from_guild(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, user_id) = (named(&request, "id"), named(&request, "user_id"));
    let player = path_of(json!({ "rpg_guild_id": id, "user_id": user_id }))?;
    let removal = guild_changes::exclude(visit.engine(), visit.member.clone(), player);
    let done = written(removal).await;
    let done = done.map(|_| Said::of("api_ok_remove_rpg_guild_member"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/fish-rewards/{id}/save`: what a filled series of the book gives.
pub async fn save_book_reward(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let step = path_with("tier", named(&request, "id"))?;
    let done = async {
        let sent = JsonBody(sent_with::<BookRewardDetails>(&request).await?);
        let change = fish_book_rewards::write(visit.engine(), visit.member.clone(), step, sent);
        written(change).await?;
        Ok(Said::of("api_ok_save_rpg_fishbook_reward"))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Closes).await
}

/// `POST /rpg/titles/{id}/owners`
pub async fn give_title(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let title = path_with("title_id", named(&request, "id"))?;
    let done = async {
        let sent = JsonBody(sent_with::<TitleGift>(&request).await?);
        let gift = title_changes::give(visit.engine(), visit.member.clone(), title, sent);
        written(gift).await?;
        Ok(Said::of("api_ok_grant_rpg_title"))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/titles/{id}/owners/{user_id}/revoke`
pub async fn take_title_back(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, user_id) = (named(&request, "id"), named(&request, "user_id"));
    let owner = path_of(json!({ "title_id": id, "user_id": user_id }))?;
    let removal = title_changes::take_back(visit.engine(), visit.member.clone(), owner);
    let done = written(removal).await;
    let done = done.map(|_| Said::of("api_ok_revoke_rpg_title"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/monsters/import`: the creatures of a file, over those of the server.
pub async fn import_bestiary(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done = async {
        let mut sent = sent_with::<BestiaryFile>(&request).await?;
        let file = JsonBody(sent["bestiary"].take());
        let import = bestiary_import::write(visit.engine(), visit.member.clone(), file);
        let imported = written(import).await?;
        let said = Said::of("api_ok_import_rpg_bestiary").on_page("eco_bestiary_import_done");
        let dropped = imported["droppedLoot"].as_i64().unwrap_or(0);
        if dropped == 0 {
            return Ok(said);
        }
        let count = dropped.to_string();
        Ok(said.but(text_with(
            "eco_bestiary_import_dropped_loot",
            &[("count", &count)],
        )))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/monsters/difficulty/{scope}`: says first what it changes.
pub async fn change_difficulty(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let scope = json!({ "scope": named(&request, "scope") });
    let picked = difficulties::pick(&request, &bestiary::DIFFICULTY, scope, |body| {
        difficulty::of_monsters(visit.engine(), visit.member.clone(), JsonBody(body))
    });
    let done = match picked.await {
        Ok(Picked::Asks(question)) => return Ok(question),
        Ok(Picked::Done(said)) => Ok(said),
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/tower/season`
pub async fn start_season(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done = async {
        let sent = JsonBody(sent_with::<TowerSeason>(&request).await?);
        let season = tower::restarts::new_season(visit.engine(), visit.member.clone(), sent);
        written(season).await?;
        Ok(Said::of("api_ok_start_rpg_tower_season"))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /rpg/{what}/{id}/{deed}`: the buttons without a field.
pub async fn act(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let [what, id, deed] = ["what", "id", "deed"].map(|name| named(&request, name));
    let done = match deed {
        "delete" | "dissolve" => delete(&visit, what, id).await,
        "on" | "off" => turn(&visit, what, id, deed).await,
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

/// `None` for what the game doesn't have.
async fn delete(visit: &Visit, what: &str, id: &str) -> Option<Done> {
    let done = async {
        let (engine, member) = (visit.engine(), visit.member.clone());
        Ok::<_, Failure>(Some(match what {
            "recipes" => {
                let recipe = path_with("recipe_id", id)?;
                written(recipe_changes::remove(engine, member, recipe)).await?;
                Said::of("api_ok_delete_rpg_recipe").on_page("eco_recipe_deleted")
            }
            "monsters" => {
                let monster = path_with("monster_id", id)?;
                written(monster_changes::remove(engine, member, monster)).await?;
                Said::of("api_ok_delete_rpg_monster").on_page("eco_toast_monster_deleted")
            }
            "dungeons" => {
                let dungeon = path_with("dungeon_id", id)?;
                let path = format!("/economy/dungeons/{}", urlencoding::encode(id));
                let sent = visit.request_with(Method::DELETE, &path, &json!({}));
                written(dungeon_changes::remove(engine, member, dungeon, sent)).await?;
                Said::of("api_ok_delete_rpg_dungeon")
            }
            "fish" => {
                let fish = path_with("key", id)?;
                written(fish_changes::remove(engine, member, fish)).await?;
                Said::of("api_ok_delete_rpg_fish")
            }
            "events" => {
                let event = path_with("event_id", id)?;
                written(adventure_changes::remove(engine, member, event)).await?;
                Said::of("api_ok_delete_rpg_event")
            }
            "quests" => {
                let quest = path_with("quest_id", id)?;
                written(quests::remove(engine, member, quest)).await?;
                Said::of("api_ok_delete_rpg_quest").on_page("eco_quest_toast_deleted")
            }
            "titles" => {
                let title = path_with("title_id", id)?;
                written(title_changes::remove(engine, member, title)).await?;
                Said::of("api_ok_delete_rpg_title")
            }
            "bosses" => {
                let boss = path_with("boss_id", id)?;
                written(raid_boss_changes::remove(engine, member, boss)).await?;
                Said::of("api_ok_delete_rpg_raid_boss").on_page("eco_raid_toast_boss_deleted")
            }
            "guilds" => {
                let guild = path_with("rpg_guild_id", id)?;
                written(guild_changes::dissolve(engine, member, guild)).await?;
                Said::of("api_ok_dissolve_rpg_guild")
            }
            "tower-rewards" => {
                let reward = path_with("reward_id", id)?;
                written(tower::reward_changes::remove(engine, member, reward)).await?;
                Said::of("api_ok_delete_rpg_tower_reward")
            }
            _ => return Ok(None),
        }))
    };
    done.await.transpose()
}

/// `None` for what isn't turned on and off.
async fn turn(visit: &Visit, what: &str, id: &str, deed: &str) -> Option<Done> {
    let is_on = deed == "on";
    let state = json!({ "enabled": is_on });
    let done = async {
        let (engine, member) = (visit.engine(), visit.member.clone());
        Ok::<_, Failure>(Some(match (what, id) {
            ("monsters", _) => {
                let monster = path_with("monster_id", id)?;
                let switch = monster_changes::switch(engine, member, monster, JsonBody(state));
                written(switch).await?;
                Said::of("api_ok_set_rpg_monster_enabled").on_page(if is_on {
                    "eco_toast_monster_enabled"
                } else {
                    "eco_toast_monster_disabled"
                })
            }
            ("dungeons", _) => {
                let dungeon = path_with("dungeon_id", id)?;
                let switch = dungeon_changes::switch(engine, member, dungeon, JsonBody(state));
                written(switch).await?;
                Said::of("api_ok_set_rpg_dungeon_enabled")
            }
            ("fish", _) => {
                let fish = path_with("key", id)?;
                written(fish_changes::switch(engine, member, fish, JsonBody(state))).await?;
                Said::of("api_ok_set_rpg_fish_enabled")
            }
            ("events", _) => {
                let event = path_with("event_id", id)?;
                let switch = adventure_changes::switch(engine, member, event, JsonBody(state));
                written(switch).await?;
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
                let dungeon = path_with("dungeon_id", id)?;
                written(dungeon_first_clear::forget(engine, member, dungeon)).await?;
                Said::of("api_ok_reset_rpg_dungeon_first_clear")
            }
            ("fish-rewards", _, "reset") => {
                let step = path_with("tier", id)?;
                written(fish_book_rewards::reset(engine, member, step)).await?;
                Said::of("api_ok_reset_rpg_fishbook_reward")
            }
            // One of the bot, changed by the server: it goes back to what it was.
            ("monsters", _, "restore") => {
                let monster = path_with("monster_id", id)?;
                written(monster_changes::remove(engine, member, monster)).await?;
                Said::of("api_ok_delete_rpg_monster").on_page("eco_toast_monster_restored")
            }
            ("raid", "bosses", "restore") => {
                let restored = written(raid_boss_changes::restore(engine, member)).await?;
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
                done_by_bot(visit, Method::POST, "/economy/raid/start", &json!({})).await?;
                Said::of("api_ok_start_rpg_raid").on_page("eco_raid_toast_started")
            }
            ("tower", "players" | "everything", "reset") => {
                let body = JsonBody(json!({ "everything": id == "everything" }));
                written(tower::restarts::reset(engine, member, body)).await?;
                Said::of("api_ok_reset_rpg_tower")
            }
            _ => return Ok(None),
        }))
    };
    done.await.transpose()
}

fn named<'a>(request: &'a Page, name: &str) -> &'a str {
    request.get_path(name).unwrap_or_default()
}

/// The tab the change was sent from, which says what became of it.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Done,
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
