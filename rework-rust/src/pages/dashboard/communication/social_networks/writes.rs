//! What the page changes. The bot follows: it asks each network whether the account
//! exists, with the keys only it has. The settings of what is already followed at
//! Hugging Face, and what is no longer followed, are written by `guild::social_follows`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{GITHUB, HUGGING_FACE, Network, network_in, show};
use crate::{
    common::response::Failure,
    formulaires::social_follows::FollowSettings,
    guild::{
        access::Own,
        social_follows::{hugging_face_changes, unfollowing},
    },
    pages::dashboard::{
        communication::answers::{ask_bot, written_by},
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saved, why_refused,
            },
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
            route_answers::path_with,
            translated_texts::text,
        },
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
    let form = request.form::<FollowSettings>(FollowSettings::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    if !form.names(network.key) {
        let why = text(network.key_missing);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let sent = form.body();
    if network.name == HUGGING_FACE {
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
    Ok(saved(moved_to(page, &list)))
}
