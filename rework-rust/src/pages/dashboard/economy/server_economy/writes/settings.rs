//! The settings, the pace and the switches.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{SAVED, Then, answer};
use crate::{
    quick_setup,
    settings::{Gambling, GameChannels},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{Said, answer_at_once, answer_of_write, sent_form_values},
    visit::{member_visit::Visit, opened_page::OpenedPage},
};
use guild_economy::{
    formulaires::{GameSettings, PacePick, Reset},
    game_settings::{gambling, reset, rpg_channels, settings, settings_changes},
};
use tools::{answers::route_answers::read_answer, forms::htmx_forms::check_action};

/// `POST /economy/settings/save`: one form for three routes. The channels of the game
/// and the gambling games are written only when they change, as the bot's page does:
/// each writes the rules of several commands.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<GameSettings>(&request).await {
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
    // None of the three changes what the others compare.
    let (are_settings_kept, are_channels_kept, are_games_kept) = tokio::join!(
        are_the_settings(visit, &sent),
        are_the_channels(visit, channels.as_ref()),
        are_the_games(visit, games.as_ref()),
    );
    let said = if are_settings_kept {
        Said::default()
    } else {
        change_settings(visit, sent).await?
    };
    if let Some(channels) = channels
        && !are_channels_kept
    {
        answer_of_write(rpg_channels::save_channels(
            visit.engine(),
            visit.member.clone(),
            JsonBody(json!({ "channelIds": channels })),
        ))
        .await?;
    }
    if let Some(games) = games
        && !are_games_kept
    {
        answer_of_write(gambling::save_gambling(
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
async fn are_the_channels(visit: &Visit, sent: Option<&Value>) -> bool {
    let Some(sent) = sent else {
        return false;
    };
    let saved = rpg_channels::read(visit.engine(), visit.member.clone());
    let Some(saved) = read_answer::<GameChannels>(saved).await else {
        return false;
    };
    let mut saved: Vec<&str> = saved.channel_ids.iter().map(String::as_str).collect();
    let sent = sent.as_array().into_iter().flatten();
    let mut sent: Vec<&str> = sent.filter_map(Value::as_str).collect();
    saved.sort_unstable();
    sent.sort_unstable();
    saved == sent
}

async fn are_the_games(visit: &Visit, sent: Option<&Value>) -> bool {
    let Some(sent) = sent else {
        return false;
    };
    let saved = gambling::read(visit.engine(), visit.member.clone());
    let saved = read_answer::<Gambling>(saved).await;
    saved.zip(sent.as_object()).is_some_and(|(saved, sent)| {
        saved.games.len() == sent.len()
            && sent
                .iter()
                .all(|(id, is_open)| saved.games.get(id).is_some_and(|saved| is_open == saved))
    })
}

/// `PATCH /economy/config`, whose route holds the rights and the limits.
async fn change_settings(visit: &Visit, sent: Value) -> Result<Said, Failure> {
    let change = settings_changes::change(visit.engine(), visit.member.clone(), JsonBody(sent));
    answer_of_write(change).await?;
    Ok(Said::of(SAVED))
}

/// `POST /economy/blackmarket/save`
pub async fn save_black_market(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<GameSettings>(&request).await {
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
    let sent = sent_form_values::<PacePick>(&request).await;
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
    let done = match sent_form_values::<Reset>(&request).await {
        Ok(sent) => {
            let reset = reset::reset_game(visit.engine(), visit.member.clone(), JsonBody(sent));
            answer_of_write(reset).await.map(drop)
        }
        Err(failure) => Err(failure),
    };
    let said = Said::of("api_ok_reset_economy").on_page("eco_toast_reset_success");
    let done = done.map(|()| said);
    answer(&engine, &visit, request, done, Then::Stays).await
}
