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
use base::common::{web::response::Failure, writing::format::is_discord_id};
use formulaires::channels_management::{
    ChannelFeature, RenamedChannel, RenamedOpenChannel, ReservedOpenChannel,
};
use guild_channels::{
    management::channel_feature,
    threads::auto_threads::{Doing, enter},
};
use guild_core::journal;
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, refused, why_refused},
    page::member_visit::{OwnVisit, Visit},
};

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
    let path = format!("{PATH}/channel/{id}");
    let done = match change.as_str() {
        "feature" => turn_feature(&engine, &visit, &request, &id).await,
        "rename" => {
            let form = request.form::<RenamedChannel>(RenamedChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let name = form.cleaned::<String>("name").unwrap_or_default();
                    let sent = ask(&visit, Method::PATCH, &path, json!({ "name": name })).await;
                    sent.map(|_| ())
                }
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        "delete" => {
            check_action(&request).await?;
            let sent = ask(&visit, Method::DELETE, &path, json!({})).await;
            sent.map(|_| ())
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
    let name = channel_feature::switch_feature(engine, visit.guild_id(), channel_id, &form).await?;
    let (action, state) = if form.is_on() {
        ("Activation", "activé")
    } else {
        ("Désactivation", "désactivé")
    };
    let entry = journal::Entry {
        module: "Salons",
        action: &format!("{action} : {name}"),
        details: &format!("Salon {channel_id} · {name} {state}"),
        kind: "Settings",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, &visit.member, entry).await;
    Ok(())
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
    let path = format!("{PATH}/sticky/{}", urlencoding::encode(&id));
    let (method, path) = match change.as_str() {
        "repost" => (Method::POST, format!("{path}/repost")),
        "delete" => (Method::DELETE, path),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    if let Err(failure) = ask(&visit, method, &path, json!({})).await {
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
    let path = format!("{PATH}/temp-voice/channels/{}", urlencoding::encode(&id));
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
