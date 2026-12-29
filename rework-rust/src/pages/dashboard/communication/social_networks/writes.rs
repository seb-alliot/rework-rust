//! What the page changes. The bot follows on YouTube, Twitch and GitHub: it asks each
//! whether the account exists, with the keys only it has. What is followed at Hugging Face,
//! and what is no longer followed, are written by `guild::social_follows`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{GITHUB, HUGGING_FACE, Network, network_in, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::{ask_bot, written_by},
    visit::member_visit::{OwnVisit, Visit},
};
use form_shared::page_form::PageForm;
use guild_core::access::Own;
use guild_social_follows::{
    formulaires::{FollowSettings, HuggingFaceFollow},
    hugging_face_changes, unfollowing,
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{
        accepted, check_action, is_from_htmx, leaving_for, moved_to, refused, saved_form,
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

/// `POST /social-networks/{tab}/follows/save`: a follow is found by its name, new or
/// not.
pub async fn save_follow(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(network) = network_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = write_follow(&visit, &request, network).await;
    answer(&engine, &visit, request, network, written).await
}

/// `POST /social-networks/{tab}/follows/{follow_id}/remove`
pub async fn unfollow(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(network) = network_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = remove_follow(&visit, &request, network).await;
    answer(&engine, &visit, request, network, written).await
}

async fn write_follow(visit: &Visit, request: &Page, network: &Network) -> Result<Value, Failure> {
    let is_hugging_face = network.name == HUGGING_FACE;
    let sent = if is_hugging_face {
        let form = accepted::<HuggingFaceFollow>(request, HuggingFaceFollow::NAME).await?;
        let sent = request.prisme.checked_data().cloned().unwrap_or_default();
        Value::Object(form.body(&sent))
    } else {
        let form = accepted::<FollowSettings>(request, FollowSettings::NAME).await?;
        form.body()
    };
    if sent[network.key].as_str().unwrap_or_default().is_empty() {
        let why = text(network.key_missing);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if is_hugging_face {
        let member = Own(visit.member.clone());
        let saved = hugging_face_changes::save(visit.engine(), member, JsonBody(sent));
        return written_by(saved).await;
    }
    let path = format!("/social-follows/{}", network.name);
    ask_bot(visit, Method::POST, &path, &sent).await
}

async fn remove_follow(visit: &Visit, request: &Page, network: &Network) -> Result<Value, Failure> {
    check_action(request).await?;
    let id = request.get_path("follow_id").unwrap_or_default();
    let id = path_with("follow_id", id)?;
    let engine = visit.engine();
    let member = Own(visit.member.clone());
    match network.name {
        "youtube" => written_by(unfollowing::youtube(engine, member, id)).await,
        "twitch" => written_by(unfollowing::twitch(engine, member, id)).await,
        GITHUB => written_by(unfollowing::github(engine, member, id)).await,
        _ => written_by(unfollowing::hugging_face(engine, member, id)).await,
    }
}

/// The follows of `network`; or why it was refused, the window staying open.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    network: &'static Network,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let list = link_to(visit.guild_id(), &network.path());
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &list).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(leaving_for(&request, &list));
    }
    let page = show(engine, visit, request, network).await?;
    Ok(saved_form(moved_to(page, &list)))
}
