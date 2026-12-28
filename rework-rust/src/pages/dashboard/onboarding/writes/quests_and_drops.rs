//! What the steps `animation` and `animation-drops` write.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::steps::minutes_between_drops;
use base_discord::server_content::channels;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{answer_of_write, sent_form_values},
    visit::member_visit::Visit,
};
use forms_server_settings::FirstDrops;
use guild_core::access::Own;
use guild_drops::settings_changes;
use guild_quests::{formulaires::QuestForm, save_quest};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{accepted, with_failure_message},
    writing::translated_texts::text,
};

/// The one that needs nothing else: the coins ask for an economy, the points for clans,
/// an object for a catalogue.
const KIND: &str = "XP";
const MINUTES_TO_TAKE_ONE: i32 = 60;

/// `POST …/quest`: one of the quests offered.
pub async fn add_quest(visit: Visit, request: Page) -> Result<Response, Failure> {
    let quest = JsonBody(sent_form_values::<QuestForm>(&request).await?);
    let member = Own(visit.member.clone());
    answer_of_write(save_quest(visit.engine(), member, quest)).await?;
    let done = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(done, &text("api_ok_create_quest")))
}

/// `POST …/drops`: the drops are turned on, which the bot does itself, then the one that
/// gives experience gets its pace.
pub async fn set_up_drops(visit: Visit, request: Page) -> Result<Response, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &text(why));
    let form = accepted::<FirstDrops>(&request, FirstDrops::NAME).await?;
    let minutes =
        minutes_between_drops(form.rhythm()).ok_or_else(|| refused("onb_drops_save_failed"))?;
    let channel = form.channel_id();
    if !channels::is_of_server(channel, visit.guild_id()).await? {
        return Err(refused("onb_drops_channel_required"));
    }
    let settings = json!({
        "dropsEnabled": true,
        "dropChannelId": channel,
        "dropLifetimeMinutes": MINUTES_TO_TAKE_ONE,
    });
    let settings = visit.request_with(Method::PUT, "/drops", &settings);
    let member = Own(visit.member.clone());
    let saved = settings_changes::save_settings(visit.engine(), member, settings);
    answer_of_write(saved).await?;

    let pace = JsonBody(json!({ "enabled": true, "intervalMinutes": minutes }));
    let member = Own(visit.member.clone());
    let kind = path_with("kind", KIND)?;
    answer_of_write(settings_changes::write_kind(
        visit.engine(),
        member,
        kind,
        pace,
    ))
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
