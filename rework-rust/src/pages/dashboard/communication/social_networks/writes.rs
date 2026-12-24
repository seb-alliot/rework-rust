//! What the page changes. The bot follows: it asks each network whether the account
//! exists, with the keys only it has. The settings of what is already followed at
//! Hugging Face, and what is no longer followed, are written by `guild::social_follows`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{GITHUB, HUGGING_FACE, Network, network_in, show};
use base::common::web::response::Failure;
use form_shared::page_form::PageForm;
use guild_core::access::Own;
use guild_social_follows::{
    formulaires::{FollowSettings, HuggingFaceFollow},
    hugging_face_changes, unfollowing,
};
use pages_core::dashboard::{
    communication::answers::{ask_bot, written_by},
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{
            accepted, check_action, is_from_htmx, leaving_for, moved_to, refused, saved_form,
        },
        page::{
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
        },
        writing::translated_texts::text,
    },
};

/// `POST /social-networks/{tab}/follows/save`: the bot finds a follow by its name, new
/// or not.
pub async fn save_follow(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(network) = network_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = write_follow(&engine, &visit, &request, network).await;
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

async fn write_follow(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    network: &Network,
) -> Result<Value, Failure> {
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
        let changed = hugging_face_changes::change(engine, &visit.member, &sent).await?;
        if let Some(follow) = changed {
            return Ok(follow);
        }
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
