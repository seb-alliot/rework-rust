//! What the buttons of the tabs do: apply a preset, split or archive a channel,
//! decide of an alert. Each one answers its tab as it is then.
use runique::{http::request::Request as Page, prelude::*, translation::t};

use super::{Tab, show};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use forms_channels_management::{AppliedPreset, JudgedChannel, ResolvedAlert};
use guild_channels::health::{
    alerts,
    channel_health::{Doing, enter},
    moved_channels,
};
use guild_core::network::data_server;
use tools::{
    forms::htmx_forms::{is_from_htmx, refused, why_refused, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::text,
};

/// `POST /channel-health`
pub async fn apply_preset(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let sent = request.form::<AppliedPreset>(AppliedPreset::NAME);
    let done = match ValidationForm::try_form(sent, &request).await {
        Ok(preset) => {
            preset.apply(&engine.db, visit.guild_id()).await?;
            forget_server_at_once(&engine, visit.guild_id()).await;
            Ok(())
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, Tab::Presets, done).await
}

/// `POST /channel-health/overview/{change}`: `split` or `archive`.
pub async fn change_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let sent = request.form::<JudgedChannel>(JudgedChannel::NAME);
    let guild_id = visit.guild_id();
    let done = match (request.get_path("change"), channel_in(&request, sent).await) {
        (Some("split" | "archive"), Err(failure)) => Err(failure),
        (Some("split"), Ok(channel_id)) => {
            let made = moved_channels::split(&engine, guild_id, &channel_id).await;
            made.map(|_| ())
        }
        (Some("archive"), Ok(channel_id)) => {
            moved_channels::put_away(&engine, guild_id, &channel_id).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, Tab::Overview, done).await
}

/// `POST /channel-health/archives/restore`: the channel back where it was.
pub async fn restore_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let sent = request.form::<JudgedChannel>(JudgedChannel::NAME);
    let done = match channel_in(&request, sent).await {
        Ok(channel_id) => moved_channels::restore(&engine, &visit.member, &channel_id).await,
        Err(failure) => Err(failure),
    };
    let (is_done, is_htmx) = (done.is_ok(), is_from_htmx(&request.headers));
    let shown = answer(&engine, &visit, request, Tab::Alerts, done).await?;
    if is_done && is_htmx {
        let said = text("channel_health_channel_restored_toast");
        return Ok(with_failure_message(shown, &said));
    }
    Ok(shown)
}

/// The channel that was sent.
async fn channel_in(request: &Page, sent: JudgedChannel) -> Result<String, Failure> {
    match ValidationForm::try_form(sent, request).await {
        Ok(channel) => Ok(channel.channel_id()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// `POST /channel-health/alerts/{alert_id}`: a suggestion is left aside, or its
/// channel split or archived.
pub async fn resolve_alert(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let sent = request.form::<ResolvedAlert>(ResolvedAlert::NAME);
    let done = match ValidationForm::try_form(sent, &request).await {
        Ok(decision) => {
            let alert_id = request.get_path("alert_id").unwrap_or_default();
            if decision.is_applied() {
                alerts::apply(&engine, &visit.member, alert_id, None).await
            } else {
                dismiss(&engine, &visit, &decision, alert_id).await
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, Tab::Alerts, done).await
}

/// Leaves the alert aside, one of this server.
async fn dismiss(
    engine: &AEngine,
    visit: &Visit,
    decision: &ResolvedAlert,
    alert_id: &str,
) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, visit.guild_id()).await;
    let member_id = &visit.member.session.user_id;
    if !decision
        .resolve(&engine.db, &data_id, alert_id, member_id)
        .await?
    {
        let why = t("api.channel_health_alert_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(engine, visit.guild_id()).await;
    Ok(())
}

/// `tab` as it is once the button did its work: alone for htmx, opened again
/// otherwise. The channels are judged again after one changed.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    done: Result<(), Failure>,
) -> Result<Response, Failure> {
    let runs = tab == Tab::Overview;
    let query = if runs { "?run=1" } else { "" };
    let address = link_to(visit.guild_id(), &format!("{}{query}", tab.path()));
    if let Err(failure) = done {
        return Ok(refused(&request, failure, &address).await);
    }
    if is_from_htmx(&request.headers) {
        return show(engine, visit, request, tab, runs, None).await;
    }
    Ok(Redirect::to(&address).into_response())
}
