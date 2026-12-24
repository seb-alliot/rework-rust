//! The guilds, the books and the titles of the players.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Then, answer, named};
use crate::bestiary;
use base::common::web::{request::JsonBody, response::Failure};
use guild_economy::{
    creatures::bestiary_import,
    fishing::fish_book_rewards,
    formulaires::{
        FishBookReward, PlayerGuild,
        general::role_playing::{BestiaryFile, TitleGift, TowerSeason},
    },
    game_settings::difficulty,
    people::{guild_changes, title_changes},
    tower,
};
use page_difficulties::{self as difficulties, Picked};
use pages_core::dashboard::{
    economy::page_writes::{Said, answer_of_write, sent_form_values},
    shared::{
        answers::route_answers::{path_of, path_with},
        forms::htmx_forms::check_action,
        page::member_visit::Visit,
        writing::translated_texts::text_with,
    },
};

/// `POST /rpg/guilds/{id}/save`
pub async fn save_guild(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let guild = path_with("rpg_guild_id", named(&request, "id"))?;
    let done = async {
        let sent = JsonBody(sent_form_values::<PlayerGuild>(&request).await?);
        let change = guild_changes::change(visit.engine(), visit.member.clone(), guild, sent);
        answer_of_write(change).await?;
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
    let done = answer_of_write(removal).await;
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
        let sent = JsonBody(sent_form_values::<FishBookReward>(&request).await?);
        let change = fish_book_rewards::write(visit.engine(), visit.member.clone(), step, sent);
        answer_of_write(change).await?;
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
        let sent = JsonBody(sent_form_values::<TitleGift>(&request).await?);
        let gift = title_changes::give(visit.engine(), visit.member.clone(), title, sent);
        answer_of_write(gift).await?;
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
    let done = answer_of_write(removal).await;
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
        let mut sent = sent_form_values::<BestiaryFile>(&request).await?;
        let file = JsonBody(sent["bestiary"].take());
        let import = bestiary_import::import_bestiary(visit.engine(), visit.member.clone(), file);
        let imported = answer_of_write(import).await?;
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
        let sent = JsonBody(sent_form_values::<TowerSeason>(&request).await?);
        let season = tower::restarts::new_season(visit.engine(), visit.member.clone(), sent);
        answer_of_write(season).await?;
        Ok(Said::of("api_ok_start_rpg_tower_season"))
    };
    let done = done.await;
    answer(&engine, &visit, request, done, Then::Stays).await
}
