//! The features turned on, the channels changed, the history read again.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Settings, ask, finish, in_path, say_without_redrawing};
use crate::{Asked, PATH, Tab};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use forms_channels_management::{
    ChannelFeature, RenamedChannel, RenamedOpenChannel, ReservedOpenChannel,
};
use guild_channels::{
    management::{channel_feature, one_channel, pinned},
    threads::auto_threads::{Doing, enter},
};
use tools::forms::htmx_forms::{check_action, refused, why_refused};

/// `POST /channels-management/by-channel/{channel_id}/{change}`: `feature`,
/// `rename` or `delete`.
pub async fn change_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, change) = (in_path(&request, "channel_id"), in_path(&request, "change"));
    let doing = if change == "delete" {
        Doing::Removing
    } else {
        Doing::Writing
    };
    enter(&engine.db, &visit.member, doing).await?;
    if !is_discord_id(&id) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let done = match change.as_str() {
        "feature" => turn_feature(&engine, &visit, &request, &id).await,
        "rename" => {
            let form = request.form::<RenamedChannel>(RenamedChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let name = form.cleaned::<String>("name").unwrap_or_default();
                    let renamed = one_channel::rename(&engine, &visit.member, &id, &name).await;
                    renamed.map(|_| ())
                }
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        "delete" => {
            check_action(&request).await?;
            one_channel::remove_channel(&engine, &visit.member, &id).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked {
        channel: (change != "delete").then_some(id),
        ..Asked::default()
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::ByChannel);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::ByChannel, &asked, |part| {
        part
    })
    .await
}

async fn turn_feature(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    channel_id: &str,
) -> Result<(), Failure> {
    let form = request.form::<ChannelFeature>(ChannelFeature::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    let (feature, is_on) = (form.feature(), form.is_on());
    channel_feature::switch_feature(engine, &visit.member, channel_id, &feature, is_on).await
}

/// `POST /channels-management/sticky/{channel_id}/{change}`: `repost` or `delete`.
pub async fn change_pinned(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, change) = (in_path(&request, "channel_id"), in_path(&request, "change"));
    let doing = if change == "delete" {
        Doing::Removing
    } else {
        Doing::Writing
    };
    enter(&engine.db, &visit.member, doing).await?;
    check_action(&request).await?;
    let done = match change.as_str() {
        "repost" => {
            let posted = pinned::post_in(&engine, &visit.member, &id).await;
            posted.map(|_| ())
        }
        "delete" => pinned::remove_from(&engine, &visit.member, &id).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::Pinned);
        return Ok(refused(&request, failure, &back).await);
    }
    // Nothing of the page changes: what is being written stays.
    if change == "repost" {
        return Ok(say_without_redrawing(
            &request,
            &visit,
            Tab::Pinned,
            "cm_sticky_reposted",
        ));
    }
    finish(&engine, &visit, request, Tab::Pinned, &asked, |part| part).await
}

/// `POST /channels-management/stats/scan`: has the bot read the old messages.
/// `force` starts over.
pub async fn scan_history(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    check_action(&request).await?;
    let sent = request.prisme.checked_data();
    let starts_over = sent.is_some_and(|sent| sent.contains_key("force"));
    let path = format!("{PATH}/rescan-stats");
    let body = json!({ "force": starts_over });
    if let Err(failure) = ask(&visit, Method::POST, &path, body).await {
        let back = Asked::default().address(visit.guild_id(), Tab::Counters);
        return Ok(refused(&request, failure, &back).await);
    }
    Ok(say_without_redrawing(
        &request,
        &visit,
        Tab::Counters,
        "cm_scan_launched",
    ))
}

/// `POST /channels-management/temp-voice/{channel_id}/{change}`: `rename`,
/// `reserve` or `close` a voice channel a member opened.
pub async fn change_open_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let asked = Asked {
        sub: Some("active".to_string()),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::TempVoice);
    let body = match in_path(&request, "change").as_str() {
        "rename" => {
            let form = request.form::<RenamedOpenChannel>(RenamedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    json!({ "name": form.cleaned::<String>("name").unwrap_or_default() })
                }
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "reserve" => {
            let form = request.form::<ReservedOpenChannel>(ReservedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => json!({ "roleId": form.role_id() }),
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "close" => {
            check_action(&request).await?;
            json!({ "action": "DELETE" })
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let id = in_path(&request, "channel_id");
    let path = format!(
        "{PATH}/temp-voice/channels/{}",
        runique::urlencoding::encode(&id)
    );
    if let Err(failure) = ask(&visit, Method::PATCH, &path, body).await {
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::TempVoice, &asked, |part| {
        part
    })
    .await
}

/// Whether `settings` are those `saved` has.
pub(super) fn are_those_of(settings: &Settings, saved: &Value) -> bool {
    let mut settings = settings.iter();
    settings.all(|(name, value)| saved[name.as_str()] == *value)
}
