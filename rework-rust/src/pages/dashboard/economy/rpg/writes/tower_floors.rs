//! What the editor of the floors and the simulator of the tower send.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::Done;
use crate::{PATH, tower::simulator::draw_climbs};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{Said, answer_of_write, ask_bot_to_change, sent_form_values},
    visit::member_visit::{Visit, render_page},
};
use guild_economy::{
    formulaires::general::role_playing::{TowerFloors, TowerPreview, TowerSimulation},
    tower,
};
use tools::{
    forms::htmx_forms::refused, page::page_links::link_to, writing::translated_texts::text,
};

const PREVIEW: &str = "pages/dashboard/economy/_rpg_tower_preview.html";

#[derive(Serialize)]
struct Preview<'a> {
    /// The image itself, `data:image/…`.
    image: &'a str,
    label: String,
}

/// `is_clan`: those of the tower of the clans.
pub(super) async fn save_floors(visit: &Visit, request: &Page, is_clan: bool) -> Done {
    let sent = sent_form_values::<TowerFloors>(request).await?;
    // Without a list the route takes every floor away: a file that can't be read must not.
    if !sent["floors"].is_array() {
        let why = text("save_failed");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let (engine, member, body) = (visit.engine(), visit.member.clone(), JsonBody(sent));
    if is_clan {
        answer_of_write(tower::clan_changes::draw(engine, member, body)).await?;
        return Ok(Said::of("api_ok_save_rpg_clan_tower_layout"));
    }
    answer_of_write(tower::settings_changes::draw(engine, member, body)).await?;
    Ok(Said::of("api_ok_save_rpg_tower_layout"))
}

/// The image of a floor as the players will see it, drawn by the bot.
pub(super) async fn preview_floor(visit: &Visit, request: Page) -> Response {
    let drawn = async {
        let floor = sent_form_values::<TowerPreview>(&request).await?;
        ask_bot_to_change(visit, Method::POST, "/economy/tower/preview", &floor).await
    };
    match drawn.await {
        Ok(drawn) => {
            let preview = Preview {
                image: drawn["image"].as_str().unwrap_or_default(),
                label: text("eco_tower_preview_title"),
            };
            render_page(request, PREVIEW, None, "preview", &preview)
        }
        Err(why) => refused(&request, why, &link_to(visit.guild_id(), PATH)).await,
    }
}

/// Climbs played with the settings that are saved.
pub(super) async fn simulate_climbs(visit: &Visit, request: Page) -> Response {
    let sent = match sent_form_values::<TowerSimulation>(&request).await {
        Ok(sent) => sent,
        Err(why) => return draw_climbs(request, Err(why), ""),
    };
    let heats = sent["heat"].as_array().into_iter().flatten();
    let bits = heats.filter_map(|heat| heat.as_str()?.parse::<u32>().ok());
    let asked: Value = json!({
        "className": sent["fighter"],
        "runs": sent["runs"],
        "skills": sent["skills"],
        "heatMask": bits.fold(0, |mask, bit| mask | bit),
    });
    let climbs = tower::simulation::simulate(visit.engine(), visit.member.clone(), JsonBody(asked));
    let climbs = answer_of_write(climbs).await;
    draw_climbs(
        request,
        climbs,
        sent["currency"].as_str().unwrap_or_default(),
    )
}
