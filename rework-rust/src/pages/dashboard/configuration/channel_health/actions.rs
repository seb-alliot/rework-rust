//! What the buttons of the tabs do: apply a preset, split or archive a channel,
//! decide of an alert. Each one answers its tab as it is then.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{PATH, Tab, show};
use base::{cache::shared_with_bot::forget_server_at_once, common::web::response::Failure};
use formulaires::channels_management::{AppliedPreset, JudgedChannel, ResolvedAlert};
use guild_channels::health::channel_health::{Doing, enter};
use guild_core::network::data_server;
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    forms::htmx_forms::{is_from_htmx, refused, why_refused},
    page::{
        member_visit::{OwnVisit, Visit},
        page_links::link_to,
    },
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

/// `POST /channel-health/overview/{change}`: `split` or `archive`. The bot does it.
pub async fn change_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let change = match request.get_path("change") {
        Some("split") => "split",
        Some("archive") => "archive",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let sent = request.form::<JudgedChannel>(JudgedChannel::NAME);
    let done = match ValidationForm::try_form(sent, &request).await {
        Ok(channel) => visit
            .send_to_bot(
                Method::POST,
                &format!("{PATH}/{change}"),
                &json!({ "channelId": channel.channel_id() }),
            )
            .await
            .map(|_| ())
            .map_err(|refusal| {
                Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
            }),
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, Tab::Overview, done).await
}

/// `POST /channel-health/alerts/{alert_id}`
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
            let data_id = data_server(&engine.db, visit.guild_id()).await;
            let member_id = &visit.member.session.user_id;
            if decision
                .resolve(&engine.db, &data_id, alert_id, member_id)
                .await?
            {
                forget_server_at_once(&engine, visit.guild_id()).await;
                Ok(())
            } else {
                let why = t("api.channel_health_alert_not_found");
                Err(Failure::refused(StatusCode::NOT_FOUND, &why))
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, Tab::Alerts, done).await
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
