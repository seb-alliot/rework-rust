//! `/channels-management/temp-voice/generators/{row}`: the voice channels that make
//! temporary ones, besides the main one.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use std::ops::ControlFlow;

use super::{
    super::{
        Asked, PATH, Tab, answer, said_by_the_bot,
        writes::{ask, finish, in_path},
    },
    RowState, Which, alter, draw, keys, place_of_row, put_row, row_changed_meanwhile, sent_row,
    settled, unread,
};
use crate::voice::temp_voice;
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    server_choices::voice_channels,
};
use forms_channels_management::VoiceGenerator;
use guild_channels::threads::auto_threads::{Doing, enter};
use tools::{
    forms::{
        form_choices::channel_name,
        htmx_forms::{check_action, refused, saved_form, saying_for_information},
    },
    writing::translated_texts::text_with,
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management/_generator.html";

/// `GET …/new`: one more.
pub async fn new_generator(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    show(&visit, request, Which::New).await
}

pub async fn save_generator(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let (key, row, sent) = sent_row(&request, VoiceGenerator::NAME, VoiceGenerator::body).await;
    let done = match sent {
        Ok(()) => store(&visit, &key, &row).await,
        Err(failure) => Err(failure),
    };
    let (done, notices) = match done {
        Ok((at, notices)) => (Ok(at), notices),
        Err(failure) => (Err(failure), None),
    };
    let back = Asked::default().address(visit.guild_id(), Tab::TempVoice);
    let state = RowState::of(&temp_voice::generators_address(&visit), &key);
    let is_done = done.is_ok();
    match settled(&request, &back, state, row, done).await {
        ControlFlow::Break(response) => Ok(response),
        ControlFlow::Continue(which) => {
            let part = show(&visit, request, which).await?;
            Ok(match notices {
                Some(notices) => saying_for_information(part, &notices),
                None if is_done => saved_form(part),
                None => part,
            })
        }
    }
}

/// `POST …/{row}/{change}`: `delete`.
pub async fn change_generator(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    check_action(&request).await?;
    let (key, change) = (in_path(&request, "row"), in_path(&request, "change"));
    let asked = Asked::default();
    let mut config = answer::ask(&visit).await.ok_or_else(unread)?;
    let rows = &mut config.temp_voice_generators;
    let done = match keys(rows).iter().position(|each| *each == key) {
        Some(at) if alter(rows, at, &change) => save_generators(&visit, &config).await.map(|_| ()),
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
        None => Err(row_changed_meanwhile()),
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::TempVoice);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::TempVoice, &asked, |part| {
        part
    })
    .await
}

async fn show(visit: &Visit, request: Page, which: Which) -> Result<Response, Failure> {
    let drawn = Box::pin(temp_voice::one_generator(visit, which))
        .await
        .ok_or_else(unread)?;
    let form: VoiceGenerator = request.form(VoiceGenerator::NAME);
    Ok(draw(request, TEMPLATE, form, drawn))
}

/// Tells where the generator is once saved, and what the bot says of it.
async fn store(visit: &Visit, key: &str, row: &Value) -> Result<(usize, Option<String>), Failure> {
    let mut config = answer::ask(visit).await.ok_or_else(unread)?;
    let rows = &mut config.temp_voice_generators;
    let at = place_of_row(&keys(rows), key)?;
    let count = rows.len() + usize::from(at.is_none());
    let at = put_row(rows, at, row);
    if let Some(why) = why_left_out(visit, &config, at).await {
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let answer = save_generators(visit, &config).await?;
    let notices = said_by_the_bot::notices(&answer);
    let kept = answer::ask(visit).await.ok_or_else(unread)?;
    if kept.temp_voice_generators.len() == count {
        return Ok((at, notices));
    }
    let number = (at + 2).to_string();
    let why = notices
        .unwrap_or_else(|| text_with("api_notice_tv_generator_no_channel", &[("n", &number)]));
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// Why the bot would leave out the generator at `at`: it would drop it without a word
/// from the list that is saved. The main one is the first of those the page counts.
async fn why_left_out(visit: &Visit, config: &answer::Answer, at: usize) -> Option<String> {
    let rows = &config.temp_voice_generators;
    let number = (at + 2).to_string();
    if at >= temp_voice::MOST_GENERATORS {
        let most = temp_voice::MOST_GENERATORS.to_string();
        let values = [("n", number.as_str()), ("max", most.as_str())];
        return Some(text_with("api_notice_tv_generator_cap", &values));
    }
    let channel = rows[at]["channelId"].as_str().filter(|id| !id.is_empty())?;
    let is_main = config.temp_voice_channel_id.as_deref() == Some(channel);
    let twin = rows
        .iter()
        .enumerate()
        .position(|(other, row)| other != at && row["channelId"].as_str() == Some(channel));
    if !is_main && twin.is_none() {
        return None;
    }
    let name = channel_name(channel, &voice_channels(visit).await.unwrap_or_default());
    let values = [("n", number.as_str()), ("name", name.as_str())];
    let Some(twin) = twin.filter(|_| !is_main) else {
        return Some(text_with("api_notice_tv_generator_is_main", &values));
    };
    let first = (twin + 2).to_string();
    let values = [values[0], values[1], ("first", first.as_str())];
    Some(text_with("api_notice_tv_generator_duplicate", &values))
}

/// Without the main channel and its category, the bot would look for them again.
async fn save_generators(visit: &Visit, config: &answer::Answer) -> Result<Value, Failure> {
    let body = json!({
        "tempVoiceEnabled": config.temp_voice_enabled,
        "tempVoiceChannelId": config.temp_voice_channel_id,
        "tempVoiceCategoryId": config.temp_voice_category_id,
        "tempVoiceGenerators": config.temp_voice_generators,
    });
    ask(visit, Method::PATCH, PATH, body).await
}
